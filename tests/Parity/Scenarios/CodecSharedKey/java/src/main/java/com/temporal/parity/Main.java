package com.temporal.parity;

import com.google.protobuf.ByteString;
import com.temporal.parity.runner.ParityRunner;
import io.temporal.api.common.v1.Payload;
import io.temporal.common.converter.CodecDataConverter;
import io.temporal.common.converter.DefaultDataConverter;
import io.temporal.payload.codec.PayloadCodec;
import io.temporal.workflow.WorkflowInterface;
import io.temporal.workflow.WorkflowMethod;
import java.nio.charset.StandardCharsets;
import java.security.MessageDigest;
import java.util.Arrays;
import java.util.List;
import java.util.stream.Collectors;
import javax.crypto.Cipher;
import javax.crypto.Mac;
import javax.crypto.spec.IvParameterSpec;
import javax.crypto.spec.SecretKeySpec;

public final class Main {

    private static final String KEY_SEED = "temporal-parity-key";
    private static final String KEY_ID = "parity-key-1";
    private static final String ENCODING = "binary/encrypted";
    private static final int IV_LENGTH = 16;
    private static final String INPUT = "secret-input";

    @WorkflowInterface
    public interface CodecSharedKeyWorkflow {
        @WorkflowMethod(name = "Parity_CodecSharedKey")
        String run(String input);
    }

    public static final class CodecSharedKeyWorkflowImpl implements CodecSharedKeyWorkflow {
        @Override
        public String run(String input) {
            return input + ":processed";
        }
    }

    public static final class SharedKeyCodec implements PayloadCodec {
        private final byte[] key;

        public SharedKeyCodec() {
            try {
                key = MessageDigest.getInstance("SHA-256").digest(KEY_SEED.getBytes(StandardCharsets.UTF_8));
            } catch (Exception e) {
                throw new IllegalStateException(e);
            }
        }

        private byte[] xorStream(byte[] iv, byte[] data) throws Exception {
            Cipher cipher = Cipher.getInstance("AES/CTR/NoPadding");
            cipher.init(Cipher.ENCRYPT_MODE, new SecretKeySpec(key, "AES"), new IvParameterSpec(iv));
            return cipher.doFinal(data);
        }

        private Payload encode(Payload payload) {
            try {
                byte[] data = payload.getData().toByteArray();
                Mac mac = Mac.getInstance("HmacSHA256");
                mac.init(new SecretKeySpec(key, "HmacSHA256"));
                byte[] iv = Arrays.copyOf(mac.doFinal(data), IV_LENGTH);
                return Payload.newBuilder()
                    .putMetadata("encoding", ByteString.copyFromUtf8(ENCODING))
                    .putMetadata("encryption-key-id", ByteString.copyFromUtf8(KEY_ID))
                    .putMetadata("encryption-original-encoding", payload.getMetadataOrThrow("encoding"))
                    .setData(ByteString.copyFrom(iv).concat(ByteString.copyFrom(xorStream(iv, data))))
                    .build();
            } catch (Exception e) {
                throw new IllegalStateException(e);
            }
        }

        private Payload decode(Payload payload) {
            if (!ENCODING.equals(payload.getMetadataOrThrow("encoding").toStringUtf8())) {
                return payload;
            }
            String keyId = payload.getMetadataOrThrow("encryption-key-id").toStringUtf8();
            if (!KEY_ID.equals(keyId)) {
                throw new IllegalStateException("unknown encryption key: " + keyId);
            }
            try {
                byte[] data = payload.getData().toByteArray();
                return Payload.newBuilder()
                    .putMetadata("encoding", payload.getMetadataOrThrow("encryption-original-encoding"))
                    .setData(ByteString.copyFrom(xorStream(
                        Arrays.copyOf(data, IV_LENGTH),
                        Arrays.copyOfRange(data, IV_LENGTH, data.length))))
                    .build();
            } catch (Exception e) {
                throw new IllegalStateException(e);
            }
        }

        @Override
        public List<Payload> encode(List<Payload> payloads) {
            return payloads.stream().map(this::encode).collect(Collectors.toList());
        }

        @Override
        public List<Payload> decode(List<Payload> payloads) {
            return payloads.stream().map(this::decode).collect(Collectors.toList());
        }
    }

    public static void main(String[] args) throws Exception {
        ParityRunner.useDataConverter(
            new CodecDataConverter(DefaultDataConverter.newDefaultInstance(), List.of(new SharedKeyCodec())));
        ParityRunner.run(args, "codec-shared-key", "parity", "parity-java-task-queue",
            CodecSharedKeyWorkflow.class,
            new Class<?>[]{CodecSharedKeyWorkflowImpl.class},
            new Object[]{},
            (client, stub) -> stub.run(INPUT),
            INPUT + ":processed");
    }

    private Main() {}
}
