// Test-only reference using the same public JCA calls and byte layout as
// bd6bf45 BackupEnvelope.kt. Operates only on the synthetic CI fixture.
import java.io.*;
import java.nio.charset.StandardCharsets;
import java.security.SecureRandom;
import java.util.Arrays;
import java.util.Base64;
import javax.crypto.*;
import javax.crypto.spec.*;
class BackupJcaFixture {
  static final String PHRASE="Synthetic fixture 🔐 only";
  static SecretKeySpec key(byte[] salt) throws Exception {
    PBEKeySpec spec=new PBEKeySpec(PHRASE.toCharArray(),salt,600_000,256);
    try {return new SecretKeySpec(SecretKeyFactory.getInstance("PBKDF2WithHmacSHA256").generateSecret(spec).getEncoded(),"AES");}
    finally {spec.clearPassword();}
  }
  public static void main(String[] a) throws Exception {
    if(a.length!=1) throw new Exception("choose test direction");
    if(a[0].equals("seal")) {
      byte[] salt=new byte[16];new SecureRandom().nextBytes(salt);
      Cipher c=Cipher.getInstance("AES/GCM/NoPadding");c.init(Cipher.ENCRYPT_MODE,key(salt));
      String fixture="{\"app\":\"cu-student-portal\",\"version\":1,\"exported_at\":1,\"subjects\":[{\"name\":\"JCA fixture only\",\"code\":\"JCA1\",\"credits\":3,\"baseAttended\":2,\"baseTotal\":4,\"source\":\"cuims-webview\"}]}";
      ByteArrayOutputStream out=new ByteArrayOutputStream();out.write(salt);out.write(c.getIV());out.write(c.doFinal(fixture.getBytes(StandardCharsets.UTF_8)));
      System.out.println("{\"cuEncryptedV1\":\""+Base64.getEncoder().encodeToString(out.toByteArray())+"\"}");
    } else if(a[0].equals("verify-rust")) {
      String packet=new String(System.in.readAllBytes(),StandardCharsets.UTF_8).trim(); String start="{\"cuEncryptedV1\":\"";
      if(!packet.startsWith(start)||!packet.endsWith("\"}")) throw new Exception("wrong envelope");
      byte[] data=Base64.getDecoder().decode(packet.substring(start.length(),packet.length()-2));
      Cipher c=Cipher.getInstance("AES/GCM/NoPadding");c.init(Cipher.DECRYPT_MODE,key(Arrays.copyOf(data,16)),new GCMParameterSpec(128,data,16,12));
      String text=new String(c.doFinal(data,28,data.length-28),StandardCharsets.UTF_8);
      if(!text.contains("\"app\":\"cu-student-portal\"") || !text.contains("\"name\":\"Rust fixture only\"") || !text.contains("\"baseAttended\":2")) throw new Exception("unexpected synthetic payload");
      System.out.println("JCA authenticated the Rust-generated fixture.");
    } else throw new Exception("unknown direction");
  }
}
