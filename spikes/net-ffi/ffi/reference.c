#include <jni.h>

JNIEXPORT jlong JNICALL Java_app_tgcloud_probe_Native_completedBytes(
        JNIEnv *env, jclass cls, jlong done, jlong total) {
    (void)env;
    (void)cls;
    return done >= 0 && done <= total ? done : -1;
}
