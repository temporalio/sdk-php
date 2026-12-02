<?php

/**
 * This file is part of Temporal package.
 *
 * For the full copyright and license information, please view the LICENSE
 * file that was distributed with this source code.
 */

declare(strict_types=1);

namespace Temporal\DataConverter\ExternalStorage\S3;

use Temporal\Api\Common\V1\Payload;
use Temporal\DataConverter\ExternalStorage\StorageDriverActivityInfo;
use Temporal\DataConverter\ExternalStorage\StorageDriverClaim;
use Temporal\DataConverter\ExternalStorage\StorageDriverInterface;
use Temporal\DataConverter\ExternalStorage\StorageDriverRetrieveContext;
use Temporal\DataConverter\ExternalStorage\StorageDriverStoreContext;
use Temporal\DataConverter\ExternalStorage\StorageDriverWorkflowInfo;
use Temporal\Exception\DataConverterException;
use Temporal\Internal\ExternalStorage\ObjectKey;
use Temporal\Internal\ExternalStorage\StoredObject;

/**
 * @experimental This API is experimental and may change in the future.
 */
final class S3StorageDriver implements StorageDriverInterface
{
    public const TYPE = 'aws.s3driver';
    public const DEFAULT_NAME = 'aws.s3driver';
    public const DEFAULT_MAX_PAYLOAD_SIZE = 50 * 1024 * 1024;
    private const MAX_KEY_BYTES = 1024;
    private const UNSAFE_CHARACTERS = "/[^A-Za-z0-9!\\-_.*'()]/";

    /**
     * @var \Closure(StorageDriverStoreContext, Payload): string
     */
    private readonly \Closure $bucket;

    private readonly int $maxPayloadSize;

    /**
     * @param string|\Closure(StorageDriverStoreContext, Payload): string $bucket
     * @param non-empty-string $name
     */
    public function __construct(
        private readonly S3StorageClientInterface $client,
        string|\Closure $bucket,
        private readonly string $name = self::DEFAULT_NAME,
        int $maxPayloadSize = self::DEFAULT_MAX_PAYLOAD_SIZE,
    ) {
        if ($bucket === '') {
            throw new \InvalidArgumentException('The S3 bucket must not be empty.');
        }

        if ($maxPayloadSize < 0) {
            throw new \InvalidArgumentException(\sprintf('`maxPayloadSize` must be positive, got %d.', $maxPayloadSize));
        }

        $this->bucket = \is_string($bucket) ? static fn(): string => $bucket : $bucket;
        $this->maxPayloadSize = $maxPayloadSize === 0 ? self::DEFAULT_MAX_PAYLOAD_SIZE : $maxPayloadSize;
    }

    public function getName(): string
    {
        return $this->name;
    }

    public function getType(): string
    {
        return self::TYPE;
    }

    public function store(StorageDriverStoreContext $context, array $payloads): array
    {
        $claims = [];
        foreach (StoredObject::serialize($payloads, $this->maxPayloadSize) as $index => [$data, $digest]) {
            $bucket = ($this->bucket)($context, $payloads[$index]);
            if ($bucket === '') {
                throw new DataConverterException('The S3 bucket selector returned an empty bucket.');
            }

            $key = self::objectKey($context, $digest);
            $context->limiter->permit($payloads[$index], function () use ($bucket, $key, $data): void {
                $exists = self::call('existence check', $bucket, $key, fn(): bool => $this->client->objectExists($bucket, $key));
                if (!$exists) {
                    self::call('upload', $bucket, $key, fn() => $this->client->putObject($bucket, $key, $data));
                }
            });

            $claims[] = new StorageDriverClaim([
                'bucket' => $bucket,
                'key' => $key,
                'hash_algorithm' => StoredObject::HASH_ALGORITHM,
                'hash_value' => $digest,
            ]);
        }

        return $claims;
    }

    public function retrieve(StorageDriverRetrieveContext $context, array $claims): array
    {
        $payloads = [];
        foreach ($claims as $claim) {
            $bucket = StoredObject::claimField($claim, 'bucket');
            $key = StoredObject::claimField($claim, 'key');
            $data = $context->limiter->permit(
                $claim,
                fn(): string => self::call('download', $bucket, $key, fn(): string => $this->client->getObject($bucket, $key)),
            );
            $payloads[] = StoredObject::restore($data, $claim, "bucket=$bucket, key=$key");
        }

        return $payloads;
    }

    /**
     * @template TResult
     * @param \Closure(): TResult $request
     * @return TResult
     */
    private static function call(string $operation, string $bucket, string $key, \Closure $request): mixed
    {
        try {
            return $request();
        } catch (\Throwable $e) {
            throw new DataConverterException(
                \sprintf('%s failed [bucket=%s, key=%s]: %s', $operation, $bucket, $key, $e->getMessage()),
                previous: $e,
            );
        }
    }

    private static function objectKey(StorageDriverStoreContext $context, string $digest): string
    {
        $key = ObjectKey::build($context->target, $context->namespace, $digest, self::encode(...));
        if (\strlen($key) <= self::MAX_KEY_BYTES) {
            return $key;
        }

        $namespace = $context->target instanceof StorageDriverWorkflowInfo || $context->target instanceof StorageDriverActivityInfo
            ? $context->target->namespace
            : $context->namespace;

        return ObjectKey::build(null, $namespace, $digest, self::encode(...));
    }

    private static function encode(string $value): string
    {
        return ObjectKey::encodeBytes($value, self::UNSAFE_CHARACTERS);
    }
}
