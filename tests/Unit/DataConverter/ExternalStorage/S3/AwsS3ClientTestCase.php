<?php

declare(strict_types=1);

namespace Temporal\Tests\Unit\DataConverter\ExternalStorage\S3;

use Aws\Handler\Guzzle\GuzzleHandler;
use Aws\S3\Exception\S3Exception;
use Aws\S3\S3Client;
use GuzzleHttp\Client;
use GuzzleHttp\Handler\MockHandler;
use GuzzleHttp\HandlerStack;
use GuzzleHttp\Middleware;
use GuzzleHttp\Psr7\Response;
use PHPUnit\Framework\TestCase;
use Psr\Http\Message\RequestInterface;
use Temporal\Api\Common\V1\Payload;
use Temporal\DataConverter\ExternalStorage\S3\AwsS3Client;
use Temporal\DataConverter\ExternalStorage\S3\S3StorageDriver;
use Temporal\DataConverter\ExternalStorage\StorageDriverClaim;
use Temporal\DataConverter\ExternalStorage\StorageDriverRetrieveContext;
use Temporal\DataConverter\ExternalStorage\StorageDriverStoreContext;
use Temporal\DataConverter\ExternalStorage\StorageDriverWorkflowInfo;
use Temporal\Exception\DataConverterException;
use Temporal\Tests\Unit\DataConverter\ExternalStorage\Stub\CountingLimiter;

final class AwsS3ClientTestCase extends TestCase
{
    private const ENDPOINT = 'http://s3.test';

    /** @var list<array{request: RequestInterface}> */
    private array $history = [];

    /** @var list<Response> */
    private array $responses = [];

    public function testNewObjectIsCheckedAndUploaded(): void
    {
        $payload = (new Payload())->setData('value');
        $data = $payload->serializeToString();
        $key = 'v0/ns/ns/wt/Wf%20Type/wi/wf%2F1/ri/run/d/sha256/' . \hash('sha256', $data);
        $this->responses = [new Response(404), new Response(200)];

        $claims = $this->driver()->store(
            new StorageDriverStoreContext(new StorageDriverWorkflowInfo('ns', 'wf/1', 'run', 'Wf Type'), 'ns', new CountingLimiter()),
            [$payload],
        );

        self::assertSame([
            ['HEAD', '/bucket/' . \str_replace('%', '%25', $key), ''],
            ['PUT', '/bucket/' . \str_replace('%', '%25', $key), $data],
        ], $this->sent());
        self::assertEquals([new StorageDriverClaim([
            'bucket' => 'bucket',
            'key' => $key,
            'hash_algorithm' => 'sha256',
            'hash_value' => \hash('sha256', $data),
        ])], $claims);
    }

    public function testExistingObjectIsNotUploaded(): void
    {
        $this->responses = [new Response(200)];

        $this->driver()->store(self::storeContext(), [(new Payload())->setData('value')]);

        self::assertSame(['HEAD'], \array_column($this->sent(), 0));
    }

    public function testFailedExistenceCheckIsReported(): void
    {
        $this->responses = [self::error(403, 'AccessDenied')];
        $payload = (new Payload())->setData('value');

        $e = self::failure(fn() => $this->driver()->store(self::storeContext(), [$payload]));

        self::assertSame(['HEAD'], \array_column($this->sent(), 0));
        self::assertS3Failure($e, 'existence check', self::defaultKey($payload), 403, 'AccessDenied');
    }

    public function testFailedUploadIsReported(): void
    {
        $this->responses = [new Response(404), self::error(500, 'InternalError')];
        $payload = (new Payload())->setData('value');

        $e = self::failure(fn() => $this->driver()->store(self::storeContext(), [$payload]));

        self::assertSame(['HEAD', 'PUT'], \array_column($this->sent(), 0));
        self::assertS3Failure($e, 'upload', self::defaultKey($payload), 500, 'InternalError');
    }

    public function testStoredObjectIsDownloaded(): void
    {
        $payload = (new Payload())->setData('value');
        $this->responses = [new Response(200, [], $payload->serializeToString())];

        $payloads = $this->driver()->retrieve(self::retrieveContext(), [self::claim($payload)]);

        self::assertSame([['GET', '/bucket/' . \str_replace('%', '%25', self::defaultKey($payload)), '']], $this->sent());
        self::assertSame($payload->serializeToString(), $payloads[0]->serializeToString());
    }

    public function testMissingObjectIsReported(): void
    {
        $payload = (new Payload())->setData('value');
        $this->responses = [self::error(404, 'NoSuchKey')];

        $e = self::failure(fn() => $this->driver()->retrieve(self::retrieveContext(), [self::claim($payload)]));

        self::assertS3Failure($e, 'download', self::defaultKey($payload), 404, 'NoSuchKey');
    }

    public function testChangedObjectFailsTheIntegrityCheck(): void
    {
        $payload = (new Payload())->setData('value');
        $changed = (new Payload())->setData('changed')->serializeToString();
        $this->responses = [new Response(200, [], $changed)];

        $e = self::failure(fn() => $this->driver()->retrieve(self::retrieveContext(), [self::claim($payload)]));

        self::assertSame(
            \sprintf(
                'Integrity check failed [bucket=bucket, key=%s]: expected hash %s, got %s.',
                self::defaultKey($payload),
                \hash('sha256', $payload->serializeToString()),
                \hash('sha256', $changed),
            ),
            $e->getMessage(),
        );
    }

    protected function setUp(): void
    {
        $this->history = [];
        $this->responses = [];
        parent::setUp();
    }

    private static function storeContext(): StorageDriverStoreContext
    {
        return new StorageDriverStoreContext(null, 'ns', new CountingLimiter());
    }

    private static function retrieveContext(): StorageDriverRetrieveContext
    {
        return new StorageDriverRetrieveContext(new CountingLimiter());
    }

    private static function defaultKey(Payload $payload): string
    {
        return 'v0/ns/ns/d/sha256/' . \hash('sha256', $payload->serializeToString());
    }

    private static function claim(Payload $payload): StorageDriverClaim
    {
        return new StorageDriverClaim([
            'bucket' => 'bucket',
            'key' => self::defaultKey($payload),
            'hash_algorithm' => 'sha256',
            'hash_value' => \hash('sha256', $payload->serializeToString()),
        ]);
    }

    private static function error(int $status, string $code): Response
    {
        return new Response(
            $status,
            ['Content-Type' => 'application/xml'],
            "<?xml version=\"1.0\" encoding=\"UTF-8\"?><Error><Code>$code</Code><Message>$code</Message></Error>",
        );
    }

    private static function failure(\Closure $call): DataConverterException
    {
        try {
            $call();
        } catch (DataConverterException $e) {
            return $e;
        }

        self::fail('No DataConverterException was thrown.');
    }

    private static function assertS3Failure(
        DataConverterException $e,
        string $operation,
        string $key,
        int $status,
        string $code,
    ): void {
        $previous = $e->getPrevious();
        self::assertInstanceOf(S3Exception::class, $previous);
        self::assertSame([$status, $code], [$previous->getStatusCode(), $previous->getAwsErrorCode()]);
        self::assertSame(
            \sprintf('%s failed [bucket=bucket, key=%s]: %s', $operation, $key, $previous->getMessage()),
            $e->getMessage(),
        );
    }

    private function driver(): S3StorageDriver
    {
        $stack = HandlerStack::create(new MockHandler($this->responses));
        $stack->push(Middleware::history($this->history));
        $client = new S3Client([
            'region' => 'us-east-1',
            'endpoint' => self::ENDPOINT,
            'use_path_style_endpoint' => true,
            'retries' => 0,
            'credentials' => ['key' => 'key', 'secret' => 'secret'],
            'http_handler' => new GuzzleHandler(new Client(['handler' => $stack])),
        ]);

        return new S3StorageDriver(new AwsS3Client($client), 'bucket');
    }

    /**
     * @return list<array{string, string, string}>
     */
    private function sent(): array
    {
        return \array_map(
            static fn(array $transaction): array => [
                $transaction['request']->getMethod(),
                $transaction['request']->getUri()->getPath(),
                (string) $transaction['request']->getBody(),
            ],
            $this->history,
        );
    }
}
