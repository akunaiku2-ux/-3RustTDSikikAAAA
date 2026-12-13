# JNA uses reflection for structure fields and callback methods. UniFFI 0.33
# also calls Native.register for its two direct-binding classes.
-dontwarn java.awt.*
-keep class com.sun.jna.** { *; }
-keep class uniffi.probe_ffi.UniffiLib { *; }
-keep class uniffi.probe_ffi.IntegrityCheckingUniffiLib { *; }
-keep class uniffi.probe_ffi.** extends com.sun.jna.Structure { *; }
-keep interface uniffi.probe_ffi.** extends com.sun.jna.Callback { *; }
