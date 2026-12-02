<?php

declare(strict_types=1);

namespace Temporal\Tests\Unit\DataConverter\ExternalStorage;

use PHPUnit\Framework\TestCase;
use Temporal\Api\Common\V1\Payload;
use Temporal\DataConverter\ExternalStorage\ExternalStorageOptions;
use Temporal\DataConverter\ExternalStorage\StorageDriverSelectContext;
use Temporal\Tests\Unit\Internal\ExternalStorage\Stub\RecordingStorageDriver;

final class ExternalStorageTestCase extends TestCase
{
    public function testSingleDriverIsSelectedByDefault(): void
    {
        $driver = new RecordingStorageDriver();

        $options = new ExternalStorageOptions([$driver]);

        self::assertSame(['memory' => $driver], $options->drivers);
        self::assertSame($driver, ($options->driverSelector)(new StorageDriverSelectContext(null, 'default'), new Payload()));
        self::assertSame(ExternalStorageOptions::DEFAULT_PAYLOAD_SIZE_THRESHOLD, $options->payloadSizeThreshold);
        self::assertSame(8, $options->maxOperationsPerMessage);
        self::assertSame(64, $options->maxDriverOperations);
    }

    public function testSingleDriverUnderAStringKeyIsSelectedByDefault(): void
    {
        $driver = new RecordingStorageDriver();

        $options = new ExternalStorageOptions(['main' => $driver]);

        self::assertSame($driver, ($options->driverSelector)(new StorageDriverSelectContext(null, 'default'), new Payload()));
    }

    public function testEmptyDriverNameIsRejected(): void
    {
        $this->expectException(\InvalidArgumentException::class);
        $this->expectExceptionMessage('A storage driver name must not be empty.');

        new ExternalStorageOptions([new RecordingStorageDriver('')]);
    }

    public function testBudgetsMustBePositive(): void
    {
        foreach (['maxOperationsPerMessage', 'maxDriverOperations'] as $budget) {
            try {
                new ExternalStorageOptions([new RecordingStorageDriver()], ...[$budget => 0]);
                self::fail("A zero `$budget` is accepted.");
            } catch (\InvalidArgumentException $e) {
                self::assertSame("`$budget` must be a positive integer.", $e->getMessage());
            }
        }
    }

    public function testDriversAreRequired(): void
    {
        $this->expectException(\InvalidArgumentException::class);

        new ExternalStorageOptions([]);
    }

    public function testNegativeThresholdIsRejected(): void
    {
        $this->expectException(\InvalidArgumentException::class);

        new ExternalStorageOptions([new RecordingStorageDriver()], payloadSizeThreshold: -1);
    }

    public function testSelectorIsRequiredForSeveralDrivers(): void
    {
        $this->expectException(\InvalidArgumentException::class);

        new ExternalStorageOptions([new RecordingStorageDriver('a'), new RecordingStorageDriver('b')]);
    }

    public function testDriverNamesMustBeUnique(): void
    {
        $this->expectException(\InvalidArgumentException::class);
        $this->expectExceptionMessage("Multiple storage drivers registered with name 'a'.");

        new ExternalStorageOptions(
            [new RecordingStorageDriver('a'), new RecordingStorageDriver('a')],
            static fn() => null,
        );
    }
}
