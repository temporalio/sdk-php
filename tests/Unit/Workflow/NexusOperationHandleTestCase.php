<?php

declare(strict_types=1);

namespace Temporal\Tests\Unit\Workflow;

use PHPUnit\Framework\Attributes\DataProvider;
use React\Promise\Deferred;
use PHPUnit\Framework\Attributes\CoversClass;
use Temporal\Tests\Unit\AbstractUnit;
use Temporal\Workflow\NexusOperationHandle;

#[CoversClass(NexusOperationHandle::class)]
final class NexusOperationHandleTestCase extends AbstractUnit
{
    public function testGetResultAsyncReturnsTheWrappedPromise(): void
    {
        $deferred = new Deferred();
        $handle = new NexusOperationHandle(
            operationToken: null,
            rawResult: $deferred->promise(),
        );

        $received = null;
        $handle->getResultAsync()->then(
            function ($v) use (&$received): void {
                $received = $v;
            },
        );

        $deferred->resolve('hello');
        self::assertSame('hello', $received);
    }

    public function testGetResultAsyncIsIdempotent(): void
    {
        $handle = new NexusOperationHandle(
            operationToken: null,
            rawResult: (new Deferred())->promise(),
        );

        self::assertSame($handle->getResultAsync(), $handle->getResultAsync());
    }

    public static function operationTokens(): iterable
    {
        yield 'sync operation' => [null];
        yield 'async operation' => ['op-token-xyz'];
    }

    #[DataProvider('operationTokens')]
    public function testOperationTokenIsAvailableWhileResultIsPending(?string $token): void
    {
        $handle = new NexusOperationHandle(
            operationToken: $token,
            rawResult: (new Deferred())->promise(),
        );

        self::assertSame($token, $handle->getOperationToken());
    }
}
