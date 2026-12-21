# R8 rules for Titanium Guard on Android.
# Keep entry points that Android starts from the manifest.
-keep class com.shadow.powerguard.PowerGuardApp { *; }
-keep class com.shadow.powerguard.MainActivity { *; }
-keep class com.shadow.powerguard.SettingsActivity { *; }
-keep class com.shadow.powerguard.RemindersActivity { *; }
-keep class com.shadow.powerguard.LockActivity { *; }
-keep class com.shadow.powerguard.AlarmActivity { *; }
-keep class com.shadow.powerguard.MessageActivity { *; }
-keep class com.shadow.powerguard.IntegrityActivity { *; }
-keep class com.shadow.powerguard.MonitorService { *; }
-keep class com.shadow.powerguard.AlarmService { *; }
-keep class com.shadow.powerguard.BootReceiver { *; }

# Keep the integrity and crypto code and their names, so a future audit can
# read the release mapping and so reflection cannot strip these classes.
-keep class com.shadow.powerguard.Integrity { *; }
-keep class com.shadow.powerguard.IntegrityBaseline { *; }
-keep class com.shadow.powerguard.Vault { *; }
-keep class com.shadow.powerguard.DeviceKeystore { *; }

# Keep annotations and source line numbers for readable crash reports, but
# hide the original file names.
-keepattributes SourceFile,LineNumberTable,*Annotation*
-renamesourcefileattribute SourceFile

# Remove all Android logs from release builds.
-assumenosideeffects class android.util.Log {
    public static *** v(...);
    public static *** d(...);
    public static *** i(...);
    public static *** w(...);
    public static *** e(...);
    public static *** wtf(...);
    public static *** println(...);
}

# Remove Kotlin console prints from release builds.
-assumenosideeffects class kotlin.io.ConsoleKt {
    public static *** println(...);
    public static *** print(...);
}
