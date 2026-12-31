# 保留 JNI 导出/回调类，避免混淆后 JNI 符号查找失败。
-keep class com.easytier.eui.NativeBridge { *; }
-keep class com.easytier.eui.NativeFacade { *; }
-keep class com.github.u710850609.easytiereui.AndroidHooks { *; }
