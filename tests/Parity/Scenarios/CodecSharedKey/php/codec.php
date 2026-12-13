<?php

declare(strict_types=1);

namespace Temporal\Tests\Parity\CodecSharedKey\Php;

use Temporal\Api\Common\V1\Payload;
use Temporal\DataConverter\JsonConverter;
use Temporal\DataConverter\PayloadConverterInterface;
use Temporal\DataConverter\Type;

const KEY_SEED = 'temporal-parity-key';
const KEY_ID = 'parity-key-1';
const ENCODING = 'binary/encrypted';
const CIPHER = 'aes-256-ctr';
const IV_LENGTH = 16;

function encryption_key(): string
{
    return \hash('sha256', KEY_SEED, true);
}

function encrypt_payload(Payload $plain): Payload
{
    $data = $plain->getData();
    $iv = \substr(\hash_hmac('sha256', $data, encryption_key(), true), 0, IV_LENGTH);
    $cipherText = \openssl_encrypt($data, CIPHER, encryption_key(), \OPENSSL_RAW_DATA, $iv);

    return new Payload([
        'metadata' => [
            'encoding' => ENCODING,
            'encryption-key-id' => KEY_ID,
            'encryption-original-encoding' => $plain->getMetadata()['encoding'],
        ],
        'data' => $iv . $cipherText,
    ]);
}

function decrypt_payload(Payload $encrypted): Payload
{
    $metadata = $encrypted->getMetadata();
    if ($metadata['encryption-key-id'] !== KEY_ID) {
        throw new \RuntimeException("unknown encryption key: {$metadata['encryption-key-id']}");
    }
    $data = $encrypted->getData();
    $plain = \openssl_decrypt(\substr($data, IV_LENGTH), CIPHER, encryption_key(), \OPENSSL_RAW_DATA, \substr($data, 0, IV_LENGTH));

    return new Payload([
        'metadata' => ['encoding' => $metadata['encryption-original-encoding']],
        'data' => $plain,
    ]);
}

final class EncryptedJsonConverter implements PayloadConverterInterface
{
    public function __construct(
        private readonly JsonConverter $json = new JsonConverter(),
    ) {}

    public function getEncodingType(): string
    {
        return ENCODING;
    }

    public function toPayload($value): ?Payload
    {
        if (!\is_string($value)) {
            return null;
        }

        return encrypt_payload($this->json->toPayload($value));
    }

    public function fromPayload(Payload $payload, Type $type)
    {
        return $this->json->fromPayload(decrypt_payload($payload), $type);
    }
}
