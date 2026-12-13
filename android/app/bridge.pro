# JNA uses reflection for structure fields and callback methods. UniFFI 0.33
# also calls Native.register for its two direct-binding classes.
-dontwarn java.awt.*
-keep class com.sun.jna.** { *; }
-keep class uniffi.tg_core.UniffiLib { *; }
-keep class uniffi.tg_core.IntegrityCheckingUniffiLib { *; }
-keep class uniffi.tg_core.** extends com.sun.jna.Structure { *; }
-keep interface uniffi.tg_core.** extends com.sun.jna.Callback { *; }
