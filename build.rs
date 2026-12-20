// Bakes the brand settings into the build, and turns the shield artwork into a
// Windows icon.
//
// brand.toml holds the product name and the paths that follow from it; every
// value is passed to the code as a PG_BRAND_* environment variable.
use std::collections::HashMap;
use std::path::{Path, PathBuf};

fn main() {
    println!("cargo:rerun-if-changed=brand.toml");

    command_keys();
    brand();
    stage_assets();
    stage_payload();
}

/// Copy the two values the app needs from `command_keys.txt`, when that file
/// exists: the private key that opens a sealed `execute_command.txt`, and the
/// public key that checks who sealed it. The other two values stay out of the
/// build, because the app never seals a file.
fn command_keys() {
    println!("cargo:rerun-if-changed=command_keys.txt");
    let text = std::fs::read_to_string("command_keys.txt").unwrap_or_default();
    let pick = |name: &str| {
        text.lines()
            .map(str::trim)
            .filter(|line| !line.is_empty() && !line.starts_with('#'))
            .find_map(|line| {
                let (key, value) = line.split_once(':')?;
                (key.trim() == name)
                    .then(|| value.trim().to_string())
                    .filter(|value| !value.is_empty())
            })
            .unwrap_or_default()
    };
    let box_private = pick("box_private");
    let sign_public = pick("sign_public");
    if box_private.is_empty() != sign_public.is_empty() {
        println!(
            "cargo:warning=PowerGuard: command_keys.txt needs both box_private and sign_public"
        );
    } else if !box_private.is_empty() {
        println!(
            "cargo:warning=PowerGuard: sealed command files only (command key baked into this build)"
        );
    }
    println!("cargo:rustc-env=PG_COMMAND_BOX_PRIVATE={box_private}");
    println!("cargo:rustc-env=PG_COMMAND_SIGN_PUBLIC={sign_public}");
}

/// Find a file by name anywhere under `assets/`, so the artwork can be moved
/// into sub-folders (`assets/Logos/...`) without breaking the build.
fn find_asset(name: &str) -> Option<PathBuf> {
    fn walk(dir: &Path, name: &str, depth: u32) -> Option<PathBuf> {
        if depth > 4 {
            return None;
        }
        let mut dirs = Vec::new();
        for entry in std::fs::read_dir(dir).ok()?.flatten() {
            let path = entry.path();
            if path.is_dir() {
                dirs.push(path);
            } else if path
                .file_name()
                .map(|n| n.eq_ignore_ascii_case(name))
                .unwrap_or(false)
            {
                return Some(path);
            }
        }
        dirs.sort();
        dirs.into_iter().find_map(|d| walk(&d, name, depth + 1))
    }
    walk(Path::new("payload/assets"), name, 0)
}

/// Copy the artwork into OUT_DIR so the code can `include_bytes!` it, and build
/// the Windows icon from whichever shield.png is present.
fn stage_assets() {
    println!("cargo:rerun-if-changed=payload/assets");
    let out = PathBuf::from(std::env::var("OUT_DIR").expect("OUT_DIR"));
    let Some(shield) = find_asset("shield.png") else {
        println!("cargo:warning=PowerGuard: no shield.png under payload/assets/, so there is no icon");
        return;
    };
    let _ = std::fs::copy(&shield, out.join("shield.png"));
    if let Some(gif) = find_asset("animation.gif") {
        let _ = std::fs::copy(&gif, out.join("animation.gif"));
    } else {
        println!("cargo:warning=PowerGuard: no animation.gif under payload/assets/, the build needs it");
    }
    embed_icon(&shield, &out);
}

/// Embed every file under `payload/` as a table of its relative path and bytes,
/// so the installer can recreate the same folders (`assets/`, `fonts/`, and
/// anything added beside them) inside the install folder.
fn stage_payload() {
    println!("cargo:rerun-if-changed=payload");
    println!("cargo:rerun-if-changed=extension");

    fn collect(dir: &Path, base: &Path, found: &mut Vec<(String, PathBuf)>) {
        let Ok(entries) = std::fs::read_dir(dir) else {
            return;
        };
        for entry in entries.flatten() {
            let path = entry.path();
            if path.is_dir() {
                collect(&path, base, found);
            } else if path.is_file() {
                let Ok(rel) = path.strip_prefix(base) else {
                    continue;
                };
                found.push((rel.to_string_lossy().replace('\\', "/"), path));
            }
        }
    }

    let out = PathBuf::from(std::env::var("OUT_DIR").expect("OUT_DIR"));
    let base = Path::new("payload");
    let mut files = Vec::new();
    collect(base, base, &mut files);
    // The browser extension ships inside the app too, so an install, a repair
    // and an update all keep `extension/` in the install folder in step. Its
    // source lives in `extension/`; the setup scripts in `native-host/` are for
    // development and are not installed.
    let ext = Path::new("extension");
    if ext.is_dir() {
        let mut extra = Vec::new();
        collect(ext, ext, &mut extra);
        for (rel, path) in extra {
            if rel.starts_with("native-host/") {
                continue;
            }
            files.push((format!("extension/{rel}"), path));
        }
    } else {
        println!("cargo:warning=PowerGuard: no extension/ folder, so the installer has no browser extension");
    }
    files.sort();

    let mut source = String::from(
        "/// Every file from the code-side `payload/` folder, with its relative path.\npub const PAYLOAD: &[(&str, &[u8])] = &[\n",
    );
    let root = std::env::current_dir().unwrap_or_default();
    for (rel, path) in &files {
        let abs = root.join(path).to_string_lossy().to_string();
        source.push_str(&format!("    ({rel:?}, include_bytes!({abs:?})),\n"));
    }
    source.push_str("];\n");
    std::fs::write(out.join("payload.rs"), source).expect("cannot write the payload table");
}

/// Read brand.toml and pass the values (and their derived defaults) to the
/// code. Missing keys fall back to the PowerGuard names, so a clone without a
/// brand file still builds.
fn brand() {
    let mut map: HashMap<String, String> = HashMap::new();
    if let Ok(text) = std::fs::read_to_string("brand.toml") {
        for line in text.lines() {
            let line = line.trim();
            if line.is_empty() || line.starts_with('#') {
                continue;
            }
            let Some((key, value)) = line.split_once('=') else {
                continue;
            };
            let key = key.trim().to_ascii_lowercase();
            let mut value = value.trim();
            if let Some((before, _)) = value.split_once(" #") {
                value = before.trim();
            }
            let value = value.trim_matches(|c| c == '"' || c == '\'').to_string();
            if !key.is_empty() {
                map.insert(key, value);
            }
        }
    }

    let get = |key: &str| map.get(key).map(|v| v.trim().to_string()).filter(|v| !v.is_empty());
    let name = get("name").unwrap_or_else(|| "PowerGuard".to_string());
    let slug: String = name.chars().filter(|c| c.is_ascii_alphanumeric()).collect();
    let exe = get("exe").unwrap_or_else(|| format!("{name}.exe"));
    let publisher = get("publisher").unwrap_or_else(|| name.clone());
    let repo = get("repo").unwrap_or_else(|| "shadow-srpc/Titanium".to_string());
    let app_id = get("app_id").unwrap_or_else(|| format!("{slug}.BatteryMonitor"));
    let task = get("task").unwrap_or_else(|| format!("{slug}Guard"));
    let key = get("key").unwrap_or_else(|| name.clone());
    let previous = get("previous_names").unwrap_or_default();
    let signing_key = get("signing_key").unwrap_or_default();
    if !signing_key.is_empty() && signing_key.len() < 40 {
        println!("cargo:warning=PowerGuard: signing_key in brand.toml does not look like a base64 Ed25519 public key");
    }
    let report_key = get("report_key").unwrap_or_default();
    if !report_key.is_empty() && report_key.len() < 40 {
        println!("cargo:warning=PowerGuard: report_key in brand.toml does not look like a base64 X25519 public key");
    }

    for (name, value) in [
        ("PG_BRAND_NAME", name),
        ("PG_BRAND_EXE", exe),
        ("PG_BRAND_PUBLISHER", publisher),
        ("PG_BRAND_REPO", repo),
        ("PG_BRAND_APP_ID", app_id),
        ("PG_BRAND_TASK", task),
        ("PG_BRAND_KEY", key),
        ("PG_BRAND_PREVIOUS", previous),
        ("PG_BRAND_SIGNING_KEY", signing_key),
        ("PG_BRAND_REPORT_KEY", report_key),
    ] {
        println!("cargo:rustc-env={name}={value}");
    }
}

/// Build the exe icon from the shield artwork and link it as the main icon.
/// A .res file is written directly, so the build needs no Windows SDK rc.exe.
fn embed_icon(png: &Path, out: &Path) {
    let ico = out.join("powerguard.ico");
    if let Err(e) = write_ico(png, &ico) {
        println!("cargo:warning=PowerGuard: no exe icon ({e})");
        return;
    }
    let res = out.join("powerguard.res");
    if let Err(e) = write_res(&ico, &res) {
        println!("cargo:warning=PowerGuard: could not build the icon resource ({e})");
        return;
    }
    // lld-link wants a COFF object, so convert the .res with cvtres, which
    // ships with Windows. link.exe accepts the .res directly.
    if let Some(cvtres) = find_cvtres() {
        let obj = out.join("powerguard_res.obj");
        let ok = std::process::Command::new(cvtres)
            .arg("/nologo")
            .arg("/machine:x64")
            .arg(format!("/out:{}", obj.display()))
            .arg(&res)
            .status()
            .map(|s| s.success())
            .unwrap_or(false);
        if ok && obj.exists() {
            println!("cargo:rustc-link-arg-bins={}", obj.display());
            return;
        }
    }
    println!("cargo:rustc-link-arg-bins={}", res.display());
}

/// Locate the resource converter that ships with the .NET Framework.
fn find_cvtres() -> Option<PathBuf> {
    let windir = std::env::var("WINDIR")
        .map(PathBuf::from)
        .unwrap_or_else(|_| PathBuf::from(r"C:\Windows"));
    for sub in [
        "Microsoft.NET/Framework64/v4.0.30319",
        "Microsoft.NET/Framework/v4.0.30319",
    ] {
        let candidate = windir.join(sub).join("cvtres.exe");
        if candidate.exists() {
            return Some(candidate);
        }
    }
    Some(PathBuf::from("cvtres.exe"))
}

/// Write a Windows .res file holding the icon images (RT_ICON), the icon group
/// (RT_GROUP_ICON, id 1) and an asInvoker manifest (RT_MANIFEST, id 1). The
/// manifest stops Windows installer detection from showing its own UAC prompt
/// for names such as updater.exe, so every program inherits its parent's rights.
fn write_res(ico_path: &Path, res_path: &Path) -> Result<(), String> {
    let data = std::fs::read(ico_path).map_err(|e| format!("cannot read the icon: {e}"))?;
    if data.len() < 6
        || u16::from_le_bytes([data[0], data[1]]) != 0
        || u16::from_le_bytes([data[2], data[3]]) != 1
    {
        return Err("the icon file is not an .ico".to_string());
    }
    let count = u16::from_le_bytes([data[4], data[5]]) as usize;
    if count == 0 || data.len() < 6 + count * 16 {
        return Err("the icon directory is empty or cut short".to_string());
    }
    struct Entry<'a> {
        width: u8,
        height: u8,
        colours: u8,
        reserved: u8,
        planes: u16,
        bits: u16,
        bytes: &'a [u8],
    }
    let mut entries = Vec::with_capacity(count);
    for i in 0..count {
        let base = 6 + i * 16;
        let width = data[base];
        let height = data[base + 1];
        let colours = data[base + 2];
        let reserved = data[base + 3];
        let planes = u16::from_le_bytes([data[base + 4], data[base + 5]]);
        let bits = u16::from_le_bytes([data[base + 6], data[base + 7]]);
        let len = u32::from_le_bytes([
            data[base + 8],
            data[base + 9],
            data[base + 10],
            data[base + 11],
        ]) as usize;
        let offset = u32::from_le_bytes([
            data[base + 12],
            data[base + 13],
            data[base + 14],
            data[base + 15],
        ]) as usize;
        if len == 0 || offset.checked_add(len).map_or(true, |end| end > data.len()) {
            return Err("an icon image is outside the file".to_string());
        }
        entries.push(Entry {
            width,
            height,
            colours,
            reserved,
            planes,
            bits,
            bytes: &data[offset..offset + len],
        });
    }

    // The group lists the size and resource id of every image.
    let mut group = Vec::new();
    group.extend_from_slice(&0u16.to_le_bytes());
    group.extend_from_slice(&1u16.to_le_bytes());
    group.extend_from_slice(&(count as u16).to_le_bytes());
    for (i, entry) in entries.iter().enumerate() {
        group.push(entry.width);
        group.push(entry.height);
        group.push(entry.colours);
        group.push(entry.reserved);
        group.extend_from_slice(&entry.planes.to_le_bytes());
        group.extend_from_slice(&entry.bits.to_le_bytes());
        group.extend_from_slice(&(entry.bytes.len() as u32).to_le_bytes());
        group.extend_from_slice(&((i + 1) as u16).to_le_bytes());
    }

    let mut out = Vec::new();
    for (i, entry) in entries.iter().enumerate() {
        res_entry(&mut out, 3, (i + 1) as u32, entry.bytes);
    }
    res_entry(&mut out, 14, 1, &group);
    let manifest = r#"<?xml version="1.0" encoding="UTF-8" standalone="yes"?>
<assembly xmlns="urn:schemas-microsoft-com:asm.v1" manifestVersion="1.0">
  <trustInfo xmlns="urn:schemas-microsoft-com:asm.v3">
    <security>
      <requestedPrivileges>
        <requestedExecutionLevel level="asInvoker" uiAccess="false"/>
      </requestedPrivileges>
    </security>
  </trustInfo>
</assembly>
"#;
    res_entry(&mut out, 24, 1, manifest.as_bytes());
    let name = brand_value("name", "Titanium Guard");
    let publisher = brand_value("publisher", &name);
    let version = std::env::var("CARGO_PKG_VERSION").unwrap_or_else(|_| "0.0.0".to_string());
    let info = version_info_resource(&name, &publisher, &version);
    res_entry(&mut out, 16, 1, &info);
    std::fs::write(res_path, out).map_err(|e| format!("cannot write the icon resource: {e}"))?;
    Ok(())
}

/// Read one value from brand.toml for the Windows version resource.
fn brand_value(key: &str, default: &str) -> String {
    let Ok(text) = std::fs::read_to_string("brand.toml") else {
        return default.to_string();
    };
    for line in text.lines() {
        let line = line.trim();
        if line.is_empty() || line.starts_with('#') {
            continue;
        }
        let Some((name, value)) = line.split_once('=') else {
            continue;
        };
        if !name.trim().eq_ignore_ascii_case(key) {
            continue;
        }
        let mut value = value.trim();
        if let Some((before, _)) = value.split_once(" #") {
            value = before.trim();
        }
        let value = value.trim_matches(|c| c == '"' || c == '\'');
        if !value.is_empty() {
            return value.to_string();
        }
    }
    default.to_string()
}

fn utf16z(text: &str) -> Vec<u8> {
    text.encode_utf16()
        .chain(std::iter::once(0))
        .flat_map(|unit| unit.to_le_bytes())
        .collect()
}

fn pad4(bytes: &mut Vec<u8>) {
    while bytes.len() % 4 != 0 {
        bytes.push(0);
    }
}

fn version_block(
    key: &str,
    value: &[u8],
    value_len: u16,
    text: bool,
    children: &[Vec<u8>],
) -> Vec<u8> {
    let mut block = Vec::new();
    block.extend_from_slice(&0u16.to_le_bytes());
    block.extend_from_slice(&value_len.to_le_bytes());
    block.extend_from_slice(&(if text { 1u16 } else { 0u16 }).to_le_bytes());
    block.extend_from_slice(&utf16z(key));
    pad4(&mut block);
    block.extend_from_slice(value);
    pad4(&mut block);
    for child in children {
        block.extend_from_slice(child);
    }
    let len = block.len().min(u16::MAX as usize) as u16;
    block[0..2].copy_from_slice(&len.to_le_bytes());
    block
}

fn version_string(key: &str, value: &str) -> Vec<u8> {
    let value = utf16z(value);
    version_block(key, &value, (value.len() / 2) as u16, true, &[])
}

fn version_parts(version: &str) -> [u16; 4] {
    let mut parts = [0u16; 4];
    let base = version.split(['-', '+']).next().unwrap_or(version);
    for (i, part) in base.split('.').take(4).enumerate() {
        parts[i] = part.parse().unwrap_or(0);
    }
    parts
}

fn version_info_resource(name: &str, publisher: &str, version: &str) -> Vec<u8> {
    let [major, minor, patch, build] = version_parts(version);
    let ms = ((major as u32) << 16) | minor as u32;
    let ls = ((patch as u32) << 16) | build as u32;
    let mut fixed = Vec::new();
    for word in [
        0xFEEF04BDu32,
        0x00010000,
        ms,
        ls,
        ms,
        ls,
        0x3F,
        0,
        0x00040004,
        1,
        0,
        0,
        0,
    ] {
        fixed.extend_from_slice(&word.to_le_bytes());
    }
    let table = version_block(
        "040904B0",
        &[],
        0,
        true,
        &[
            version_string("CompanyName", publisher),
            version_string("FileDescription", name),
            version_string("FileVersion", version),
            version_string("ProductName", name),
            version_string("ProductVersion", version),
        ],
    );
    let string_info = version_block("StringFileInfo", &[], 0, true, &[table]);
    let translation = 0x04B00409u32.to_le_bytes().to_vec();
    let var = version_block("Translation", &translation, 4, false, &[]);
    let var_info = version_block("VarFileInfo", &[], 0, true, &[var]);
    version_block(
        "VS_VERSION_INFO",
        &fixed,
        fixed.len() as u16,
        false,
        &[string_info, var_info],
    )
}

/// One 32-byte resource header and its padded data.
fn res_entry(out: &mut Vec<u8>, kind: u32, name: u32, data: &[u8]) {
    out.extend_from_slice(&(data.len() as u32).to_le_bytes());
    out.extend_from_slice(&32u32.to_le_bytes());
    // A .res header stores a number as the marker 0xFFFF and a 16-bit id.
    out.extend_from_slice(&0xFFFFu16.to_le_bytes());
    out.extend_from_slice(&(kind as u16).to_le_bytes());
    out.extend_from_slice(&0xFFFFu16.to_le_bytes());
    out.extend_from_slice(&(name as u16).to_le_bytes());
    out.extend_from_slice(&0u32.to_le_bytes());
    out.extend_from_slice(&0x1010u16.to_le_bytes());
    out.extend_from_slice(&0x0409u16.to_le_bytes());
    out.extend_from_slice(&0u32.to_le_bytes());
    out.extend_from_slice(&0u32.to_le_bytes());
    out.extend_from_slice(data);
    while out.len() % 4 != 0 {
        out.push(0);
    }
}

/// Write a multi-size .ico holding the PNG as-is and nearest-neighbour
/// downscales, so Windows picks a sensible size for each place it is shown.
fn write_ico(png_path: &Path, ico_path: &Path) -> Result<(), String> {
    let bytes = std::fs::read(png_path).map_err(|e| format!("cannot read shield.png: {e}"))?;
    let mut decoder = png::Decoder::new(std::io::Cursor::new(&bytes));
    decoder.set_transformations(png::Transformations::EXPAND);
    let mut reader = decoder.read_info().map_err(|e| format!("{e}"))?;
    let mut buf = vec![0; reader.output_buffer_size()];
    let info = reader.next_frame(&mut buf).map_err(|e| format!("{e}"))?;
    let (w, h) = (info.width, info.height);
    let rgba = match info.color_type {
        png::ColorType::Rgba => buf[..info.buffer_size()].to_vec(),
        png::ColorType::Rgb => {
            let mut out = Vec::with_capacity((w * h * 4) as usize);
            for px in buf[..info.buffer_size()].chunks_exact(3) {
                out.extend_from_slice(&[px[0], px[1], px[2], 255]);
            }
            out
        }
        _ => return Err("unsupported shield.png colour type".to_string()),
    };

    let mut images: Vec<(u32, Vec<u8>)> = Vec::new();
    for size in [256u32, 64, 48, 32, 16] {
        let scaled = resize(&rgba, w, h, size);
        let data = if size == 256 {
            let mut png_bytes: Vec<u8> = Vec::new();
            {
                let mut enc = png::Encoder::new(&mut png_bytes, size, size);
                enc.set_color(png::ColorType::Rgba);
                enc.set_depth(png::BitDepth::Eight);
                let mut writer = enc.write_header().map_err(|e| format!("{e}"))?;
                writer.write_image_data(&scaled).map_err(|e| format!("{e}"))?;
            }
            png_bytes
        } else {
            icon_bitmap(&scaled, size)
        };
        images.push((size, data));
    }

    let count = images.len() as u16;
    let mut out: Vec<u8> = Vec::new();
    out.extend_from_slice(&0u16.to_le_bytes()); // reserved
    out.extend_from_slice(&1u16.to_le_bytes()); // icon
    out.extend_from_slice(&count.to_le_bytes());
    let mut offset = 6 + 16 * images.len() as u32;
    for (size, data) in &images {
        let dim = if *size >= 256 { 0u8 } else { *size as u8 };
        out.push(dim);
        out.push(dim);
        out.push(0); // palette
        out.push(0); // reserved
        out.extend_from_slice(&1u16.to_le_bytes()); // planes
        out.extend_from_slice(&32u16.to_le_bytes()); // bits per pixel
        out.extend_from_slice(&(data.len() as u32).to_le_bytes());
        out.extend_from_slice(&offset.to_le_bytes());
        offset += data.len() as u32;
    }
    for (_, data) in &images {
        out.extend_from_slice(data);
    }
    std::fs::write(ico_path, out).map_err(|e| format!("cannot write the icon: {e}"))?;
    Ok(())
}

/// Write a 32-bit bottom-up bitmap frame. Windows icon readers expect bitmap
/// frames for sizes below 256; only the 256 px frame uses PNG compression.
fn icon_bitmap(rgba: &[u8], size: u32) -> Vec<u8> {
    let pixels = (size * size * 4) as usize;
    let mask_row = ((size + 31) / 32) * 4;
    let mask_len = (mask_row * size) as usize;
    let mut out = Vec::with_capacity(40 + pixels + mask_len);
    out.extend_from_slice(&40u32.to_le_bytes());
    out.extend_from_slice(&size.to_le_bytes());
    out.extend_from_slice(&(size * 2).to_le_bytes());
    out.extend_from_slice(&1u16.to_le_bytes());
    out.extend_from_slice(&32u16.to_le_bytes());
    out.extend_from_slice(&0u32.to_le_bytes());
    out.extend_from_slice(&(pixels as u32).to_le_bytes());
    out.extend_from_slice(&[0u8; 16]);
    for y in (0..size).rev() {
        for x in 0..size {
            let i = ((y * size + x) * 4) as usize;
            out.extend_from_slice(&[rgba[i + 2], rgba[i + 1], rgba[i], rgba[i + 3]]);
        }
    }
    out.resize(out.len() + mask_len, 0);
    out
}

fn resize(src: &[u8], sw: u32, sh: u32, size: u32) -> Vec<u8> {
    let mut out = Vec::with_capacity((size * size * 4) as usize);
    for y in 0..size {
        let sy = (y as f32 * sh as f32 / size as f32).min(sh as f32 - 1.0) as u32;
        for x in 0..size {
            let sx = (x as f32 * sw as f32 / size as f32).min(sw as f32 - 1.0) as u32;
            let i = ((sy * sw + sx) * 4) as usize;
            out.extend_from_slice(&src[i..i + 4]);
        }
    }
    out
}
