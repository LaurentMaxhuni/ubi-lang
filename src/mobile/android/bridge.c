#include <jni.h>
#include "ubi.h"

// Prefix the UTF-8 bytes with a status byte. JNI strings use modified UTF-8.
JNIEXPORT jbyteArray JNICALL Java_dev_ubi_app_MainActivity_runUbi(JNIEnv *env, jclass type) {
    int32_t count = ubi_run();
    int64_t size = count < 0 ? -(int64_t)count : count;
    if (size > 4 * 1024 * 1024) return NULL;
    jbyteArray result = (*env)->NewByteArray(env, size + 1);
    if (!result) return NULL;
    jbyte *bytes = (*env)->GetByteArrayElements(env, result, NULL);
    if (!bytes) return NULL;
    bytes[0] = count < 0;
    for (int32_t i = 0; i < size; ++i) bytes[i + 1] = (jbyte)ubi_byte(i);
    (*env)->ReleaseByteArrayElements(env, result, bytes, 0);
    return result;
}
