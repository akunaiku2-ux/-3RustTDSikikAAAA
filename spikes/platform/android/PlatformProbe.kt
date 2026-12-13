package app.tgcloud.platformprobe

import android.app.Activity
import android.app.Instrumentation
import android.os.Bundle
import android.security.keystore.KeyGenParameterSpec
import android.security.keystore.KeyProperties
import java.net.InetAddress
import java.security.KeyStore
import java.security.cert.CertificateException
import java.security.cert.CertificateFactory
import java.security.cert.X509Certificate
import javax.crypto.AEADBadTagException
import javax.crypto.Cipher
import javax.crypto.KeyGenerator
import javax.crypto.spec.GCMParameterSpec
import javax.net.ssl.TrustManagerFactory
import javax.net.ssl.X509TrustManager

class PlatformProbe : Instrumentation() {
    override fun onCreate(arguments: Bundle?) {
        super.onCreate(arguments)
        start()
    }

    override fun onStart() {
        val result = Bundle()
        var stage = "keystore"
        try {
            verifyKeystore()
            stage = "resolver"
            check(InetAddress.getAllByName("localhost").let { hosts ->
                hosts.isNotEmpty() && hosts.all { it.isLoopbackAddress }
            })
            stage = "tls-trust"
            verifyTrust()
            result.putString("TG_PLATFORM_RESULT", "keystore,localhost,tls-trust:pass")
            finish(Activity.RESULT_OK, result)
        } catch (error: Exception) {
            result.putString("TG_PLATFORM_RESULT", "$stage:fail:${error.javaClass.simpleName}")
            finish(Activity.RESULT_CANCELED, result)
        }
    }

    private fun verifyKeystore() {
        val keyStore = KeyStore.getInstance("AndroidKeyStore").apply { load(null) }
        val alias = "tg-platform-fixture"
        check(!keyStore.containsAlias(alias))
        val generator = KeyGenerator.getInstance(KeyProperties.KEY_ALGORITHM_AES, "AndroidKeyStore")
        generator.init(
            KeyGenParameterSpec.Builder(alias, KeyProperties.PURPOSE_ENCRYPT or KeyProperties.PURPOSE_DECRYPT)
                .setKeySize(256)
                .setBlockModes(KeyProperties.BLOCK_MODE_GCM)
                .setEncryptionPaddings(KeyProperties.ENCRYPTION_PADDING_NONE)
                .build(),
        )
        val key = generator.generateKey()
        check(key.encoded == null)
        val plain = "synthetic fixture".toByteArray()
        val cipher = Cipher.getInstance("AES/GCM/NoPadding")
        cipher.init(Cipher.ENCRYPT_MODE, key)
        val ciphertext = cipher.doFinal(plain)
        val parameters = GCMParameterSpec(128, cipher.iv)
        cipher.init(Cipher.DECRYPT_MODE, key, parameters)
        check(cipher.doFinal(ciphertext).contentEquals(plain))
        ciphertext[0] = (ciphertext[0].toInt() xor 1).toByte()
        cipher.init(Cipher.DECRYPT_MODE, key, parameters)
        try {
            cipher.doFinal(ciphertext)
            error("tampered fixture accepted")
        } catch (_: AEADBadTagException) {
            // The emulator and its single-use alias are discarded with the runner.
        }
    }

    private fun verifyTrust() {
        val leaf = context.assets.open("untrusted.der").use {
            CertificateFactory.getInstance("X.509").generateCertificate(it) as X509Certificate
        }
        val factory = TrustManagerFactory.getInstance(TrustManagerFactory.getDefaultAlgorithm())
        factory.init(null as KeyStore?)
        val trust = factory.trustManagers.filterIsInstance<X509TrustManager>().single()
        check(trust.acceptedIssuers.isNotEmpty())
        try {
            trust.checkServerTrusted(arrayOf(leaf), "RSA")
            error("untrusted fixture accepted")
        } catch (_: CertificateException) {
            // No external endpoint, custom CA install, or insecure network policy.
        }
    }
}
