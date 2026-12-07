# Keep JNI entry points invoked against libage_prover.so.
-keep class cl.zkage.app.NativeProver {
    private static native byte[] prove(byte[], byte[], byte[], int, int, int, int, byte[], byte[], byte[], int);
}
-keep class cl.zkage.app.NativeFace {
    native long open(byte[], byte[], byte[]);
    native float[] frame(long, byte[], int, int, int);
    native void close(long);
}

# Bouncy Castle and JMRTD/SCUBA instantiate algorithms and providers via reflection.
-keep class org.bouncycastle.** { *; }
-keep class org.jmrtd.** { *; }
-keep class net.sf.scuba.** { *; }
-dontwarn org.bouncycastle.**
-dontwarn org.jmrtd.**
-dontwarn net.sf.scuba.**
