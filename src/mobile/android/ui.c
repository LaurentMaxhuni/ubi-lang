#include <jni.h>
#include <string.h>
#include "ubi.h"

JNIEXPORT jlong JNICALL Java_dev_ubi_app_MainActivity_create(JNIEnv *env, jclass cls) {
    return (jlong)(intptr_t)ubi_ui_create();
}
JNIEXPORT void JNICALL Java_dev_ubi_app_MainActivity_destroy(JNIEnv *env, jclass cls, jlong handle) {
    ubi_ui_destroy((UbiScreen *)(intptr_t)handle);
}
JNIEXPORT jbyteArray JNICALL Java_dev_ubi_app_MainActivity_send(JNIEnv *env, jclass cls, jlong handle, jbyteArray input) {
    jsize size = input ? (*env)->GetArrayLength(env, input) : 0;
    jbyte *bytes = input ? (*env)->GetByteArrayElements(env, input, NULL) : NULL;
    if (input && !bytes) return NULL;
    const char *result = ubi_ui_send((UbiScreen *)(intptr_t)handle, (uint8_t *)bytes, size);
    if (bytes) (*env)->ReleaseByteArrayElements(env, input, bytes, JNI_ABORT);
    if (!result) return NULL;
    jsize count = strlen(result);
    jbyteArray output = (*env)->NewByteArray(env, count);
    if (output) (*env)->SetByteArrayRegion(env, output, 0, count, (const jbyte *)result);
    return output;
}
