<?php

declare(strict_types=1);

namespace Temporal\Tests\Unit\Internal\Transport;

use PHPUnit\Framework\Attributes\DataProvider;
use PHPUnit\Framework\Attributes\Test;
use PHPUnit\Framework\TestCase;
use Temporal\DataConverter\EncodedValues;
use Temporal\Exception\Failure\CanceledFailure;
use Temporal\Internal\Queue\ArrayQueue;
use Temporal\Internal\Transport\Client;
use Temporal\Internal\Transport\DetachedClient;
use Temporal\Internal\Transport\Request\NewTimer;
use Temporal\Worker\Transport\Command\Server\FailureResponse;
use Temporal\Worker\Transport\Command\Server\SuccessResponse;
use Temporal\Worker\Transport\Command\Server\TickInfo;
use Temporal\Workflow;
use Temporal\Workflow\AwaitOptions;
use Temporal\Workflow\WorkflowContextInterface;
use Temporal\Workflow\WorkflowInfo;

final class DetachedClientTestCase extends TestCase
{
    public static function settlementPaths(): iterable
    {
        yield 'complete' => ['complete'];
        yield 'failure' => ['failure'];
        yield 'reject' => ['reject'];
        yield 'cancel' => ['cancel'];
    }

    #[Test]
    #[DataProvider('settlementPaths')]
    public function settledRequestsReleaseIds(string $path): void
    {
        $queue = new ArrayQueue();
        $parent = new Client($queue);
        $client = $parent->fork();
        $context = $this->createMock(WorkflowContextInterface::class);
        $context->method('getInfo')->willReturn(new WorkflowInfo());
        $tick = new TickInfo(new \DateTimeImmutable());
        $values = EncodedValues::fromValues(['result']);
        $reason = new \RuntimeException('Request failed');
        $parentRequests = new \ReflectionProperty(Client::class, 'requests');
        $requests = new \ReflectionProperty(DetachedClient::class, 'requests');

        $request = new NewTimer(AwaitOptions::new(1));
        $result = null;
        $client->request($request, $context)->then(
            static function ($value) use (&$result): void {
                $result = $value;
            },
            static function (\Throwable $failure) use (&$result): void {
                $result = $failure;
            },
        );
        $queue->pull($request->getID());

        try {
            match ($path) {
                'complete' => $client->dispatch(new SuccessResponse($values, $request->getID(), $tick)),
                'failure' => $client->dispatch(new FailureResponse($reason, $request->getID(), $tick)),
                'reject' => $client->reject($request, $reason),
                'cancel' => $client->cancel($request),
            };
        } finally {
            Workflow::setCurrentContext(null);
        }

        if ($path === 'cancel') {
            self::assertInstanceOf(CanceledFailure::class, $result);
            self::assertSame('internal cancel', $result->getMessage());
        } else {
            self::assertSame($path === 'complete' ? $values : $reason, $result);
        }
        self::assertSame([], $parentRequests->getValue($parent));
        self::assertCount(0, $requests->getValue($client));
    }

    #[Test]
    public function destroyReleasesOnlyPendingRequests(): void
    {
        $parent = new Client(new ArrayQueue());
        $client = $parent->fork();
        $other = $parent->fork();
        $settled = new NewTimer(AwaitOptions::new(1));
        $pending = new NewTimer(AwaitOptions::new(1));
        $otherPending = new NewTimer(AwaitOptions::new(1));
        $client->request($settled)->then(null, static function (): void {});
        $client->request($pending);
        $other->request($otherPending);
        $client->cancel($settled);

        $client->destroy();

        $requests = new \ReflectionProperty(Client::class, 'requests');
        self::assertSame([$otherPending->getID()], \array_keys($requests->getValue($parent)));
        $other->destroy();
        self::assertSame([], $requests->getValue($parent));
        $parent->destroy();
    }
}
