<?php

declare(strict_types=1);

namespace Temporal\Testing\ExternalStorage;

use Temporal\DataConverter\ExternalStorage\S3\S3StorageClientInterface;

/**
 * @experimental This API is experimental and may change in the future.
 */
final class InMemoryS3Client implements S3StorageClientInterface
{
    /** @var array<string, string> */
    public array $objects = [];

    public int $puts = 0;

    public function putObject(string $bucket, string $key, string $data): void
    {
        ++$this->puts;
        $this->objects["$bucket/$key"] = $data;
    }

    public function objectExists(string $bucket, string $key): bool
    {
        return isset($this->objects["$bucket/$key"]);
    }

    public function getObject(string $bucket, string $key): string
    {
        if (!isset($this->objects["$bucket/$key"])) {
            throw new \RuntimeException("No object '$bucket/$key'.");
        }

        return $this->objects["$bucket/$key"];
    }
}
