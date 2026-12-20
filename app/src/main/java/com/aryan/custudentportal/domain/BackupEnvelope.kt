package com.aryan.custudentportal.domain

import java.security.SecureRandom
import java.util.Base64
import javax.crypto.Cipher
import javax.crypto.SecretKeyFactory
import javax.crypto.spec.GCMParameterSpec
import javax.crypto.spec.PBEKeySpec
import javax.crypto.spec.SecretKeySpec
import org.json.JSONObject

/** Portable, user-requested academic export. No CUIMS credentials or device keys. */
object BackupEnvelope {
    private fun key(passphrase: String, salt: ByteArray): SecretKeySpec {
        val spec = PBEKeySpec(passphrase.toCharArray(), salt, 600_000, 256)
        return try {
            SecretKeySpec(SecretKeyFactory.getInstance("PBKDF2WithHmacSHA256").generateSecret(spec).encoded, "AES")
        } finally { spec.clearPassword() }
    }

    fun seal(json: String, passphrase: String): String {
        require(passphrase.trim().length >= 12)
        val salt = ByteArray(16).also { SecureRandom().nextBytes(it) }
        val cipher = Cipher.getInstance("AES/GCM/NoPadding")
        cipher.init(Cipher.ENCRYPT_MODE, key(passphrase, salt))
        val data = salt + cipher.iv + cipher.doFinal(json.toByteArray())
        return JSONObject().put("cuEncryptedV1", Base64.getEncoder().encodeToString(data)).toString()
    }

    fun open(json: String, passphrase: String): String {
        val root = JSONObject(json)
        if (!root.has("cuEncryptedV1")) {
            require(root.optString("app") == "cu-student-portal" && root.optInt("version") == 1)
            return json
        }
        val data = Base64.getDecoder().decode(root.getString("cuEncryptedV1"))
        require(data.size >= 44)
        val cipher = Cipher.getInstance("AES/GCM/NoPadding")
        cipher.init(Cipher.DECRYPT_MODE, key(passphrase, data.copyOf(16)), GCMParameterSpec(128, data, 16, 12))
        return String(cipher.doFinal(data, 28, data.size - 28), Charsets.UTF_8)
    }
}
