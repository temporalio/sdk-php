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
use Temporal\Nexus\Handler\MethodCanceller;
use Temporal\Worker\Environment\Environment;
use Temporal\Worker\Environment\EnvironmentInterface;
use Temporal\Worker\Transport\Command\Server\TickInfo;
use PHPUnit\Framework\Attributes\CoversClass;
use PHPUnit\Framework\TestCase;

#[CoversClass(MethodCanceller::class)]
final class MethodCancellerTest extends TestCase
{
    private const NOW = '2026-01-01T00:00:00+00:00';
    private const PAST_DEADLINE = '2025-12-31T23:59:59+00:00';
    private const FUTURE_DEADLINE = '2026-01-01T01:00:00+00:00';
    private const PAST_DEADLINE_REASON = 'deadline exceeded (2025-12-31T23:59:59+00:00)';

    private EnvironmentInterface $env;

    protected function setUp(): void
    {
        parent::setUp();
        $this->env = new Environment();
        $this->env->update(new TickInfo(time: new \DateTimeImmutable(self::NOW)));
    }

    public function testNotCancelledByDefault(): void
    {
        $canceller = new MethodCanceller($this->env);

        self::assertFalse($canceller->isCancelled());
        self::assertNull($canceller->getReason());
    }

    public function testCancelSetsReason(): void
    {
        $canceller = new MethodCanceller($this->env);
        $canceller->cancel('deadline exceeded');

        self::assertTrue($canceller->isCancelled());
        self::assertSame('deadline exceeded', $canceller->getReason());
    }

    public function testCancelIsIdempotent(): void
    {
        $canceller = new MethodCanceller($this->env);
        $count = 0;
        $canceller->addListener(ClosureMethodCancellationListener::fromCallable(
            static function () use (&$count): void {
                $count++;
            },
        ));

        $canceller->cancel('first');
        $canceller->cancel('second');

        self::assertSame('first', $canceller->getReason());
        self::assertSame(1, $count);
    }

    public function testListenersInvokedInRegistrationOrder(): void
    {
        $canceller = new MethodCanceller($this->env);
        $order = [];
        $canceller->addListener(ClosureMethodCancellationListener::fromCallable(
            static function () use (&$order): void {
                $order[] = 'a';
            },
        ));
        $canceller->addListener(ClosureMethodCancellationListener::fromCallable(
            static function () use (&$order): void {
                $order[] = 'b';
            },
        ));

        $canceller->cancel('x');

        self::assertSame(['a', 'b'], $order);
    }

    public function testListenerAddedAfterCancelInvokedImmediately(): void
    {
        $canceller = new MethodCanceller($this->env);
        $canceller->cancel('gone');

        $fired = false;
        $canceller->addListener(ClosureMethodCancellationListener::fromCallable(
            static function () use (&$fired): void {
                $fired = true;
            },
        ));

        self::assertTrue($fired);
    }

    public function testRemovedListenerNotInvoked(): void
    {
        $canceller = new MethodCanceller($this->env);
        $invoked = false;
        $listener = ClosureMethodCancellationListener::fromCallable(
            static function () use (&$invoked): void {
                $invoked = true;
            },
        );

        $canceller->addListener($listener);
        $canceller->removeListener($listener);
        $canceller->cancel('irrelevant');

        self::assertFalse($invoked);
    }

    public function testDeadlineNotExpiredYet(): void
    {
        $canceller = new MethodCanceller($this->env, new \DateTimeImmutable(self::FUTURE_DEADLINE));

        self::assertFalse($canceller->isCancelled());
        self::assertNull($canceller->getReason());
    }

    public function testExpiredDeadlineAutoCancelsOnIsCancelled(): void
    {
        $canceller = new MethodCanceller($this->env, new \DateTimeImmutable(self::PAST_DEADLINE));

        self::assertTrue($canceller->isCancelled());
        self::assertSame(self::PAST_DEADLINE_REASON, $canceller->getReason());
    }

    public function testExpiredDeadlineAutoCancelsOnGetReason(): void
    {
        $canceller = new MethodCanceller($this->env, new \DateTimeImmutable(self::PAST_DEADLINE));

        self::assertSame(self::PAST_DEADLINE_REASON, $canceller->getReason());
        self::assertTrue($canceller->isCancelled());
    }

    public function testListenerFiresOnDeadlineTrip(): void
    {
        $canceller = new MethodCanceller($this->env, new \DateTimeImmutable('2026-01-01T00:00:00.100Z'));

        $fired = false;
        $canceller->addListener(ClosureMethodCancellationListener::fromCallable(
            static function () use (&$fired): void {
                $fired = true;
            },
        ));
        self::assertFalse($canceller->isCancelled());
        self::assertFalse($fired);

        $this->env->update(new TickInfo(time: new \DateTimeImmutable('2026-01-01T00:00:01Z')));

        self::assertTrue($canceller->isCancelled());
        self::assertTrue($fired);
        self::assertSame('deadline exceeded (2026-01-01T00:00:00+00:00)', $canceller->getReason());
    }

    public function testExplicitCancelWinsOverDeadline(): void
    {
        $canceller = new MethodCanceller($this->env, new \DateTimeImmutable(self::PAST_DEADLINE));

        $canceller->cancel('shutdown');

        self::assertSame('shutdown', $canceller->getReason());
    }

    public function testAddListenerOnAlreadyExpiredDeadlineInvokesImmediately(): void
    {
        $canceller = new MethodCanceller($this->env, new \DateTimeImmutable(self::PAST_DEADLINE));

        $fired = false;
        $canceller->addListener(ClosureMethodCancellationListener::fromCallable(
            static function () use (&$fired): void {
                $fired = true;
            },
        ));

        self::assertTrue($fired);
        self::assertSame(self::PAST_DEADLINE_REASON, $canceller->getReason());
    }
}
