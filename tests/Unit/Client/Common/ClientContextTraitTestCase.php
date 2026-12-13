<?php

declare(strict_types=1);

namespace Temporal\Tests\Unit\Client\Common;

use Temporal\Client\Common\ClientContextTrait;
use Temporal\Client\Common\RpcRetryOptions;
use Temporal\Client\GRPC\ContextInterface;
use Temporal\Client\GRPC\ServiceClientInterface;
use Temporal\Internal\Support\DateInterval;

class ClientContextTraitTestCase
{
    #[\Testo\Test]
    public function testWithTimeout(): void
    {
        $mock = \JMac\Testing\Double::for(ContextInterface::class);
        $mock->expects('withTimeout')->times(1)->with(1234, DateInterval::FORMAT_MILLISECONDS, \JMac\Testing\Matching\Argument::remaining())->returns($next = \JMac\Testing\Double::for(ContextInterface::class));

        $before = $this->createClass($mock, $next);
        $client = $before->getClient();
        $after = $before->withTimeout(1.234);

        // Immutability check
        \Testo\Assert::notSame($after, $before);
        // Client wasn't changed
        \Testo\Assert::same($client, $before->getClient());
        // In the new client, the context was changed
        \Testo\Assert::notSame($after->getClient(), $before->getClient());
    }

    #[\Testo\Test]
    public function testWithDeadline(): void
    {
        $deadline = new \DateTimeImmutable();
        $mock = \JMac\Testing\Double::for(ContextInterface::class);
        $mock->expects('withDeadline')->times(1)->with($deadline, \JMac\Testing\Matching\Argument::remaining())->returns($next = \JMac\Testing\Double::for(ContextInterface::class));

        $before = $this->createClass($mock, $next);
        $client = $before->getClient();
        $after = $before->withDeadline($deadline);

        // Immutability check
        \Testo\Assert::notSame($after, $before);
        // Client wasn't changed
        \Testo\Assert::same($client, $before->getClient());
        // In the new client, the context was changed
        \Testo\Assert::notSame($after->getClient(), $before->getClient());
    }

    #[\Testo\Test]
    public function testWithRetryOptions(): void
    {
        $retry = RpcRetryOptions::new()->withMaximumAttempts(123);
        $mock = \JMac\Testing\Double::for(ContextInterface::class);
        $mock->expects('withRetryOptions')->times(1)->with($retry, \JMac\Testing\Matching\Argument::remaining())->returns($next = \JMac\Testing\Double::for(ContextInterface::class));

        $before = $this->createClass($mock, $next);
        $client = $before->getClient();
        $after = $before->withRetryOptions($retry);

        // Immutability check
        \Testo\Assert::notSame($after, $before);
        // Client wasn't changed
        \Testo\Assert::same($client, $before->getClient());
        // In the new client, the context was changed
        \Testo\Assert::notSame($after->getClient(), $before->getClient());
    }

    #[\Testo\Test]
    public function testWithMetadata(): void
    {
        $metadata = ['authorization' => ['foo-bar-token']];
        $mock = \JMac\Testing\Double::for(ContextInterface::class);
        $mock->expects('withMetadata')->times(1)->with($metadata, \JMac\Testing\Matching\Argument::remaining())->returns($next = \JMac\Testing\Double::for(ContextInterface::class));

        $before = $this->createClass($mock, $next);
        $client = $before->getClient();
        $after = $before->withMetadata($metadata);

        // Immutability check
        \Testo\Assert::notSame($after, $before);
        // Client wasn't changed
        \Testo\Assert::same($client, $before->getClient());
        // In the new client, the context was changed
        \Testo\Assert::notSame($after->getClient(), $before->getClient());
    }

    private function createClass(ContextInterface $mock, ContextInterface $next): object
    {
        $client = \JMac\Testing\Double::for(ServiceClientInterface::class);
        $client->expects('getContext')->times(1)->returns($mock);
        $newClient = \JMac\Testing\Double::for(ServiceClientInterface::class);
        $newClient->allows('getContext')->returns($next);
        $client->expects('withContext')->times(1)->with($next, \JMac\Testing\Matching\Argument::remaining())->returns($newClient);

        return new class($client) {
            use ClientContextTrait;
            public function __construct(ServiceClientInterface $client)
            {
                $this->client = $client;
            }

            public function getClient(): ServiceClientInterface
            {
                return $this->client;
            }
        };
    }
}
