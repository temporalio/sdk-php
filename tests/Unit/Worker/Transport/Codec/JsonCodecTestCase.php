<?php

declare(strict_types=1);

namespace Temporal\Tests\Unit\Worker\Transport\Codec;

use PHPUnit\Framework\TestCase;
use Temporal\Api\Failure\V1\Failure;
use Temporal\DataConverter\DataConverter;
use Temporal\DataConverter\EncodedValues;
use Temporal\Worker\Transport\Codec\JsonCodec;
use Temporal\Worker\Transport\Command\Client\UpdateResponse;

final class JsonCodecTestCase extends TestCase
{
    public function testEncodeUpdateResponseWithoutResult(): void
    {
        $command = new UpdateResponse(UpdateResponse::COMMAND_VALIDATED, null, null, 'update-id');

        self::assertSame(
            '[{"command":"UpdateValidated","options":{"id":"update-id"}}]',
            $this->createCodec()->encode([$command]),
        );
    }

    public function testEncodeUpdateResponseWithResult(): void
    {
        $command = new UpdateResponse(
            UpdateResponse::COMMAND_COMPLETED,
            EncodedValues::fromValues(['done']),
            null,
            'update-id',
        );

        self::assertSame(
            '[{"command":"UpdateCompleted","options":{"id":"update-id"},"payloads":"CiAKFgoIZW5jb2RpbmcSCmpzb24vcGxhaW4SBiJkb25lIg=="}]',
            $this->createCodec()->encode([$command]),
        );
    }

    public function testEncodeUpdateResponseWithFailure(): void
    {
        $command = new UpdateResponse(
            UpdateResponse::COMMAND_COMPLETED,
            null,
            new \RuntimeException('update failed'),
            'update-id',
        );

        [$encoded] = \json_decode($this->createCodec()->encode([$command]), true, flags: \JSON_THROW_ON_ERROR);
        $failure = new Failure();
        $failure->mergeFromString(\base64_decode($encoded['failure'], true));

        self::assertSame(['command', 'options', 'failure'], \array_keys($encoded));
        self::assertSame('UpdateCompleted', $encoded['command']);
        self::assertSame(['id' => 'update-id'], $encoded['options']);
        self::assertSame('update failed', $failure->getMessage());
        self::assertSame(\RuntimeException::class, $failure->getApplicationFailureInfo()->getType());
    }

    private function createCodec(): JsonCodec
    {
        return new JsonCodec(DataConverter::createDefault());
    }
}
