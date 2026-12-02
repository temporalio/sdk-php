<?php

declare(strict_types=1);

namespace Temporal\Tests\Unit\DataConverter\ExternalStorage\S3;

use Aws\Command;
use Aws\CommandInterface;
use Aws\MockHandler;
use Aws\Result;
use Aws\S3\Exception\S3Exception;
use Aws\S3\S3Client;
use GuzzleHttp\Psr7\Response;
use PHPUnit\Framework\TestCase;
use Temporal\DataConverter\ExternalStorage\S3\AwsS3Client;

final class AwsS3ClientTestCase extends TestCase
{
    private MockHandler $handler;

    /** @var list<array{string, array<string, mixed>}> */
    private array $commands = [];

    public function testPutObjectSendsTheData(): void
    {
        $this->handler->append(new Result());

        $this->client()->putObject('bucket', 'key', 'data');

        self::assertSame([['PutObject', 'bucket', 'key', 'data']], $this->sent('Body'));
    }

    public function testExistingObjectIsFound(): void
    {
        $this->handler->append(new Result());

        self::assertTrue($this->client()->objectExists('bucket', 'key'));
        self::assertSame([['HeadObject', 'bucket', 'key', null]], $this->sent('Body'));
    }

    public function testMissingObjectIsNotFound(): void
    {
        $this->handler->append(self::error(404));

        self::assertFalse($this->client()->objectExists('bucket', 'key'));
    }

    public function testOtherErrorOfTheExistenceCheckIsRethrown(): void
    {
        $error = self::error(403);
        $this->handler->append($error);

        try {
            $this->client()->objectExists('bucket', 'key');
            self::fail('The error is swallowed.');
        } catch (S3Exception $e) {
            self::assertSame($error, $e);
        }
    }

    public function testGetObjectReturnsTheBody(): void
    {
        $this->handler->append(new Result(['Body' => 'data']));

        self::assertSame('data', $this->client()->getObject('bucket', 'key'));
        self::assertSame([['GetObject', 'bucket', 'key', null]], $this->sent('Body'));
    }

    protected function setUp(): void
    {
        $this->commands = [];
        $this->handler = new MockHandler();
        parent::setUp();
    }

    private static function error(int $status): S3Exception
    {
        return new S3Exception(
            "Status $status",
            new Command('HeadObject'),
            ['response' => new Response($status)],
        );
    }

    private function client(): AwsS3Client
    {
        $commands = &$this->commands;
        $handler = $this->handler;

        return new AwsS3Client(new S3Client([
            'region' => 'us-east-1',
            'credentials' => ['key' => 'key', 'secret' => 'secret'],
            'handler' => static function (CommandInterface $command, mixed $request) use (&$commands, $handler) {
                $commands[] = [$command->getName(), $command->toArray()];

                return $handler($command, $request);
            },
        ]));
    }

    /**
     * @return list<array{string, mixed, mixed, mixed}>
     */
    private function sent(string $field): array
    {
        return \array_map(
            static fn(array $command): array => [
                $command[0],
                $command[1]['Bucket'] ?? null,
                $command[1]['Key'] ?? null,
                $command[1][$field] ?? null,
            ],
            $this->commands,
        );
    }
}
