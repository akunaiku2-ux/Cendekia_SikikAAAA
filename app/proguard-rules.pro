-keep class app.cendekia.native.Core { *; }
-keepclasseswithmembernames class * { native <methods>; }
-keep class com.sun.jna.** { *; }
-keepclassmembers class * { @com.google.gson.annotations.SerializedName <fields>; }
-dontwarn org.slf4j.**

# JNA references desktop AWT classes that never exist on Android (pulled in by
# CameraX/zxing). They are unreachable at runtime, so silence R8.
-dontwarn java.awt.**
-dontwarn javax.swing.**
-dontwarn sun.awt.**
