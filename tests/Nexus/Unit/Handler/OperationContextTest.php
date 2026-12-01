<?php

/**
 * This file is part of Temporal package.
 *
 * For the full copyright and license information, please view the LICENSE
 * file that was distributed with this source code.
 */

declare(strict_types=1);

namespace Temporal\Tests\Nexus\Unit\Handler;

use Temporal\Nexus\Handler\ClosureMethodCancellationListener;
use Temporal\Nexus\Handler\LinkCollection;
use Temporal\Nexus\Handler\MethodCanceller;
use Temporal\Nexus\Handler\OperationContext;
use Temporal\Nexus\Link;
use Temporal\Worker\Environment\Environment;
use Temporal\Worker\Environment\EnvironmentInterface;
use Temporal\Worker\Transport\Command\Server\TickInfo;
use PHPUnit\Framework\Attributes\CoversClass;
use PHPUnit\Framework\TestCase;

#[CoversClass(OperationContext::class)]
final class OperationContextTest extends TestCase
{
    private const PAST_DEADLINE = '2025-12-31T23:59:59+00:00';

    private EnvironmentInterface $env;

    protected function setUp(): void
    {
        parent::setUp();
        $this->env = new Environment();
        $this->env->update(new TickInfo(time: new \DateTimeImmutable('2026-01-01T00:00:00Z')));
    }

    public function testDeadline(): void
    {
        $deadline = new \DateTimeImmutable('2026-01-01T00:00:01Z');
        $ctx = new OperationContext(service: 'service', operation: 'operation', env: $this->env, deadline: $deadline);

        self::assertSame($deadline, $ctx->deadline);
    }

    public function testLinksPassedAsExistingCollectionAreUsedAsIs(): void
    {
        $collection = new LinkCollection([new Link('shared', 't')]);
        $ctx = new OperationContext(service: 's', operation: 'o', env: $this->env, links: $collection);

        self::assertSame($collection, $ctx->links);
    }

    public function testMethodCancellationDegradesWithoutCanceller(): void
    {
        $ctx = new OperationContext(service: 's', operation: 'o', env: $this->env);

        self::assertFalse($ctx->isMethodCancelled());
        self::assertNull($ctx->getMethodCancellationReason());

        $called = false;
        $listener = ClosureMethodCancellationListener::fromCallable(
            static function () use (&$called): void {
                $called = true;
            },
        );
        $ctx->addMethodCancellationListener($listener);
        $ctx->removeMethodCancellationListener($listener);
        self::assertFalse($called);
    }

    public function testMethodCancellationPropagatesFromCanceller(): void
    {
        $canceller = new MethodCanceller($this->env);
        $ctx = new OperationContext(service: 's', operation: 'o', env: $this->env, methodCanceller: $canceller);

        self::assertFalse($ctx->isMethodCancelled());

        $fired = false;
        $ctx->addMethodCancellationListener(ClosureMethodCancellationListener::fromCallable(
            static function () use (&$fired): void {
                $fired = true;
            },
        ));

        $canceller->cancel('shutdown');

        self::assertTrue($ctx->isMethodCancelled());
        self::assertSame('shutdown', $ctx->getMethodCancellationReason());
        self::assertTrue($fired);
    }

    public function testIsMethodCancelledTripsOnDeadlineWithoutCanceller(): void
    {
        $ctx = new OperationContext(
            service: 's',
            operation: 'o',
            env: $this->env,
            deadline: new \DateTimeImmutable(self::PAST_DEADLINE),
        );

        self::assertTrue($ctx->isMethodCancelled());
        self::assertSame('deadline exceeded (2025-12-31T23:59:59+00:00)', $ctx->getMethodCancellationReason());
    }

    public function testExplicitCancellerReasonBeatsDeadline(): void
    {
        $canceller = new MethodCanceller($this->env);
        $canceller->cancel('shutdown');
        $ctx = new OperationContext(
            service: 's',
            operation: 'o',
            env: $this->env,
            deadline: new \DateTimeImmutable(self::PAST_DEADLINE),
            methodCanceller: $canceller,
        );

        self::assertSame('shutdown', $ctx->getMethodCancellationReason());
    }
}
