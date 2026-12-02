<?php

declare(strict_types=1);

namespace Temporal\Tests\Unit\DataConverter\ExternalStorage\S3;

use PHPUnit\Framework\Attributes\DataProvider;
use PHPUnit\Framework\TestCase;
use Temporal\Api\Common\V1\Payload;
use Temporal\DataConverter\ExternalStorage\S3\S3StorageClientInterface;
use Temporal\DataConverter\ExternalStorage\S3\S3StorageDriver;
use Temporal\DataConverter\ExternalStorage\StorageDriverActivityInfo;
use Temporal\DataConverter\ExternalStorage\StorageDriverClaim;
use Temporal\DataConverter\ExternalStorage\StorageDriverRetrieveContext;
use Temporal\DataConverter\ExternalStorage\StorageDriverStoreContext;
use Temporal\DataConverter\ExternalStorage\StorageDriverTargetInfoInterface;
use Temporal\DataConverter\ExternalStorage\StorageDriverWorkflowInfo;
use Temporal\Exception\DataConverterException;
use Temporal\Testing\ExternalStorage\InMemoryS3Client;
use Temporal\Tests\Unit\DataConverter\ExternalStorage\Stub\CountingLimiter;

final class S3StorageDriverTestCase extends TestCase
{
    private const GO_PAYLOAD = 'ChYKCGVuY29kaW5nEgpqc29uL3BsYWluEgciaGVsbG8i';
    private const GO_HASH = '1b8435174847de88db3a8c5a764295d62add152743b3a9a730796a4c090caf8c';

    public static function provideGoClaims(): iterable
    {
        yield 'workflow with escaped values' => [
            new StorageDriverWorkflowInfo('default', 'wf/1?é', 'run-1', 'My Workflow'),
            'default',
            'v0/ns/default/wt/My%20Workflow/wi/wf%2F1%3F%C3%A9/ri/run-1/d/sha256/' . self::GO_HASH,
        ];
        yield 'workflow with empty values' => [
            new StorageDriverWorkflowInfo('ns', 'wf'),
            'default',
            'v0/ns/ns/wt/null/wi/wf/ri/null/d/sha256/' . self::GO_HASH,
        ];
        yield 'target namespace overrides the ambient one' => [
            new StorageDriverWorkflowInfo('target-ns', 'wf'),
            'ambient-ns',
            'v0/ns/target-ns/wt/null/wi/wf/ri/null/d/sha256/' . self::GO_HASH,
        ];
        yield 'tilde is escaped and S3 safe characters are kept' => [
            new StorageDriverWorkflowInfo('ns', "a~b!-_.*'()"),
            'default',
            "v0/ns/ns/wt/null/wi/a%7Eb!-_.*'()/ri/null/d/sha256/" . self::GO_HASH,
        ];
        yield 'standalone activity' => [
            new StorageDriverActivityInfo('ns', 'a/1', 'run-2', 'Act Type'),
            'default',
            'v0/ns/ns/at/Act%20Type/ai/a%2F1/ri/run-2/d/sha256/' . self::GO_HASH,
        ];
        yield 'no target' => [
            null,
            'my ns',
            'v0/ns/my%20ns/d/sha256/' . self::GO_HASH,
        ];
        yield 'no target and no namespace' => [
            null,
            '',
            'v0/ns/null/d/sha256/' . self::GO_HASH,
        ];
    }

    public static function provideMissingClaimFields(): iterable
    {
        yield 'bucket' => ['bucket'];
        yield 'key' => ['key'];
        yield 'hash_algorithm' => ['hash_algorithm'];
        yield 'hash_value' => ['hash_value'];
    }

    #[DataProvider('provideGoClaims')]
    public function testClaimMatchesTheGoDriver(
        ?StorageDriverTargetInfoInterface $target,
        string $namespace,
        string $key,
    ): void {
        $client = new InMemoryS3Client();
        $payload = new Payload();
        $payload->mergeFromString(\base64_decode(self::GO_PAYLOAD));

        $claims = (new S3StorageDriver($client, 'bucket'))->store(self::storeContext($target, $namespace), [$payload]);

        self::assertEquals([self::goClaim($key)], $claims);
        self::assertSame(\base64_decode(self::GO_PAYLOAD), $client->objects["bucket/$key"]);
    }

    public function testObjectWrittenByTheGoDriverIsRetrieved(): void
    {
        $key = 'v0/ns/default/d/sha256/' . self::GO_HASH;
        $client = new InMemoryS3Client();
        $client->objects["bucket/$key"] = \base64_decode(self::GO_PAYLOAD);

        $payloads = (new S3StorageDriver($client, 'bucket'))->retrieve(self::retrieveContext(), [self::goClaim($key)]);

        self::assertSame('"hello"', $payloads[0]->getData());
        self::assertSame('json/plain', $payloads[0]->getMetadata()['encoding']);
    }

    public function testTooLongKeyFallsBackToTheNamespaceKey(): void
    {
        $payload = new Payload();
        $payload->mergeFromString(\base64_decode(self::GO_PAYLOAD));

        $claims = (new S3StorageDriver(new InMemoryS3Client(), 'bucket'))->store(
            self::storeContext(new StorageDriverWorkflowInfo('ns', \str_repeat('日', 300))),
            [$payload],
        );

        self::assertSame('v0/ns/ns/d/sha256/' . self::GO_HASH, $claims[0]->claimData['key']);
    }

    public function testExistingObjectIsNotUploadedAgain(): void
    {
        $client = new InMemoryS3Client();
        $driver = new S3StorageDriver($client, 'bucket');
        $payload = (new Payload())->setData('same');

        $driver->store(self::storeContext(null), [$payload]);
        $driver->store(self::storeContext(null), [$payload]);

        self::assertSame(1, $client->puts);
    }

    public function testBucketCanBeResolvedPerPayload(): void
    {
        $client = new InMemoryS3Client();
        $context = self::storeContext(null);
        $contexts = [];
        $driver = new S3StorageDriver(
            $client,
            static function (StorageDriverStoreContext $context, Payload $payload) use (&$contexts): string {
                $contexts[] = $context;
                return 'bucket-' . $payload->getData();
            },
        );

        $claims = $driver->store($context, [(new Payload())->setData('a')]);

        self::assertSame('bucket-a', $claims[0]->claimData['bucket']);
        self::assertSame(['bucket-a/' . $claims[0]->claimData['key']], \array_keys($client->objects));
        self::assertSame([$context], $contexts);
    }

    public function testEmptyBucketFromTheSelectorFails(): void
    {
        $driver = new S3StorageDriver(new InMemoryS3Client(), static fn(): string => '');

        self::assertThrows(
            DataConverterException::class,
            'The S3 bucket selector returned an empty bucket.',
            static fn() => $driver->store(self::storeContext(null), [(new Payload())->setData('a')]),
        );
    }

    public function testTamperedObjectFailsTheIntegrityCheck(): void
    {
        $client = new InMemoryS3Client();
        $driver = new S3StorageDriver($client, 'bucket');
        [$claim] = $driver->store(self::storeContext(null), [(new Payload())->setData('original')]);
        $tampered = (new Payload())->setData('tampered')->serializeToString();
        $client->objects['bucket/' . $claim->claimData['key']] = $tampered;

        self::assertThrows(
            DataConverterException::class,
            \sprintf(
                'Integrity check failed [bucket=bucket, key=%s]: expected hash %s, got %s.',
                $claim->claimData['key'],
                $claim->claimData['hash_value'],
                \hash('sha256', $tampered),
            ),
            static fn() => $driver->retrieve(self::retrieveContext(), [$claim]),
        );
    }

    #[DataProvider('provideMissingClaimFields')]
    public function testClaimWithoutAFieldFails(string $field): void
    {
        $key = 'v0/ns/default/d/sha256/' . self::GO_HASH;
        $client = new InMemoryS3Client();
        $client->objects["bucket/$key"] = \base64_decode(self::GO_PAYLOAD);
        $claimData = self::goClaim($key)->claimData;
        unset($claimData[$field]);

        self::assertThrows(
            DataConverterException::class,
            "Claim missing field '$field'.",
            static fn() => (new S3StorageDriver($client, 'bucket'))->retrieve(
                self::retrieveContext(),
                [new StorageDriverClaim($claimData)],
            ),
        );
    }

    public function testUnsupportedHashAlgorithmFails(): void
    {
        $key = 'v0/ns/default/d/sha256/' . self::GO_HASH;
        $client = new InMemoryS3Client();
        $client->objects["bucket/$key"] = \base64_decode(self::GO_PAYLOAD);
        $claimData = self::goClaim($key)->claimData;
        $claimData['hash_algorithm'] = 'md5';

        self::assertThrows(
            DataConverterException::class,
            "Unsupported hash algorithm 'md5'.",
            static fn() => (new S3StorageDriver($client, 'bucket'))->retrieve(
                self::retrieveContext(),
                [new StorageDriverClaim($claimData)],
            ),
        );
    }

    public function testMissingObjectFailsTheDownload(): void
    {
        $key = 'v0/ns/default/d/sha256/' . self::GO_HASH;

        self::assertThrows(
            DataConverterException::class,
            "download failed [bucket=bucket, key=$key]: No object 'bucket/$key'.",
            static fn() => (new S3StorageDriver(new InMemoryS3Client(), 'bucket'))->retrieve(
                self::retrieveContext(),
                [self::goClaim($key)],
            ),
        );
    }

    public function testExistenceCheckErrorIsWrapped(): void
    {
        $driver = new S3StorageDriver(self::failingClient(failOn: 'objectExists'), 'bucket');
        $payload = (new Payload())->setData('a');
        $key = 'v0/ns/default/d/sha256/' . \hash('sha256', $payload->serializeToString());

        self::assertThrows(
            DataConverterException::class,
            "existence check failed [bucket=bucket, key=$key]: objectExists failed.",
            static fn() => $driver->store(self::storeContext(null), [$payload]),
        );
    }

    public function testUploadErrorIsWrapped(): void
    {
        $driver = new S3StorageDriver(self::failingClient(failOn: 'putObject'), 'bucket');
        $payload = (new Payload())->setData('a');
        $key = 'v0/ns/default/d/sha256/' . \hash('sha256', $payload->serializeToString());

        self::assertThrows(
            DataConverterException::class,
            "upload failed [bucket=bucket, key=$key]: putObject failed.",
            static fn() => $driver->store(self::storeContext(null), [$payload]),
        );
    }

    public function testEmptyBatchMakesNoRequests(): void
    {
        $client = new InMemoryS3Client();
        $driver = new S3StorageDriver($client, 'bucket');

        self::assertSame([], $driver->store(self::storeContext(null), []));
        self::assertSame([], $driver->retrieve(self::retrieveContext(), []));
        self::assertSame(0, $client->puts);
    }

    public function testEveryPayloadTakesAPermit(): void
    {
        $limiter = new CountingLimiter();
        $driver = new S3StorageDriver(new InMemoryS3Client(), 'bucket');

        $claims = $driver->store(
            new StorageDriverStoreContext(null, 'default', $limiter),
            [(new Payload())->setData('a'), (new Payload())->setData('b')],
        );
        $driver->retrieve(new StorageDriverRetrieveContext($limiter), $claims);

        self::assertSame(4, $limiter->permits);
    }

    public function testPayloadOfTheMaximumSizeIsAccepted(): void
    {
        $payload = (new Payload())->setData(\str_repeat('x', 100));
        $client = new InMemoryS3Client();

        (new S3StorageDriver($client, 'bucket', maxPayloadSize: \strlen($payload->serializeToString())))
            ->store(self::storeContext(null), [$payload]);

        self::assertSame(1, $client->puts);
    }

    public function testOversizedPayloadIsRejectedBeforeUpload(): void
    {
        $client = new InMemoryS3Client();
        $oversized = (new Payload())->setData(\str_repeat('x', 100));

        self::assertThrows(
            DataConverterException::class,
            \sprintf('Payload size %d exceeds maximum 10.', \strlen($oversized->serializeToString())),
            static fn() => (new S3StorageDriver($client, 'bucket', maxPayloadSize: 10))->store(
                self::storeContext(null),
                [(new Payload())->setData('small'), $oversized],
            ),
        );
        self::assertSame(0, $client->puts);
    }

    public function testZeroMaximumSizeMeansTheDefault(): void
    {
        $client = new InMemoryS3Client();

        (new S3StorageDriver($client, 'bucket', maxPayloadSize: 0))
            ->store(self::storeContext(null), [(new Payload())->setData(\str_repeat('x', 100))]);

        self::assertSame(1, $client->puts);
    }

    public function testNegativeMaximumSizeIsRejected(): void
    {
        self::assertThrows(
            \InvalidArgumentException::class,
            '`maxPayloadSize` must be positive, got -1.',
            static fn() => new S3StorageDriver(new InMemoryS3Client(), 'bucket', maxPayloadSize: -1),
        );
    }

    public function testEmptyBucketIsRejected(): void
    {
        self::assertThrows(
            \InvalidArgumentException::class,
            'The S3 bucket must not be empty.',
            static fn() => new S3StorageDriver(new InMemoryS3Client(), ''),
        );
    }

    public function testNameAndType(): void
    {
        $driver = new S3StorageDriver(new InMemoryS3Client(), 'bucket', name: 'custom');

        self::assertSame('custom', $driver->getName());
        self::assertSame('aws.s3driver', $driver->getType());
    }

    private static function goClaim(string $key): StorageDriverClaim
    {
        return new StorageDriverClaim([
            'bucket' => 'bucket',
            'key' => $key,
            'hash_algorithm' => 'sha256',
            'hash_value' => self::GO_HASH,
        ]);
    }

    private static function storeContext(
        ?StorageDriverTargetInfoInterface $target,
        string $namespace = 'default',
    ): StorageDriverStoreContext {
        return new StorageDriverStoreContext($target, $namespace, new CountingLimiter());
    }

    private static function retrieveContext(): StorageDriverRetrieveContext
    {
        return new StorageDriverRetrieveContext(new CountingLimiter());
    }

    private static function failingClient(string $failOn): S3StorageClientInterface
    {
        return new class($failOn) implements S3StorageClientInterface {
            public function __construct(
                private readonly string $failOn,
            ) {}

            public function putObject(string $bucket, string $key, string $data): void
            {
                $this->fail('putObject');
            }

            public function objectExists(string $bucket, string $key): bool
            {
                $this->fail('objectExists');

                return false;
            }

            public function getObject(string $bucket, string $key): string
            {
                $this->fail('getObject');

                return '';
            }

            private function fail(string $method): void
            {
                if ($method === $this->failOn) {
                    throw new \RuntimeException("$method failed.");
                }
            }
        };
    }

    /**
     * @param class-string<\Throwable> $class
     */
    private static function assertThrows(string $class, string $message, \Closure $call): void
    {
        try {
            $call();
        } catch (\Throwable $e) {
            self::assertSame([$class, $message], [$e::class, $e->getMessage()]);
            return;
        }

        self::fail("$class was not thrown.");
    }
}
