<?php

declare(strict_types=1);

namespace Temporal\Tests\Unit\Internal\Transport;

use PHPUnit\Framework\TestCase;
use React\Promise\Deferred;
use Temporal\Internal\Events\EventEmitterTrait;
use Temporal\Internal\Transport\CompletableResult;
use Temporal\Worker\LoopInterface;
use Temporal\Workflow\WorkflowContextInterface;

final class CompletableResultOnSettledTestCase extends TestCase
{
    private OnSettledTestLoop $loop;
    private Deferred $source;
    private array $log = [];

    public function testOnSettledRunsBeforeTheResultIsDelivered(): void
    {
        $result = $this->createResult(function (): void {
            $this->log[] = 'settled';
        });
        $result->then(function (string $value): void {
            $this->log[] = "fulfilled $value";
        });

        $this->source->resolve('x');
        $this->log[] = 'tick';
        $this->loop->tick();

        $this->assertSame(['settled', 'tick', 'fulfilled x'], $this->log);
    }

    public function testOnSettledRunsBeforeTheRejectionIsDelivered(): void
    {
        $result = $this->createResult(function (): void {
            $this->log[] = 'settled';
        });
        $result->then(null, function (\Throwable $e): void {
            $this->log[] = 'rejected ' . $e->getMessage();
        });

        $this->source->reject(new \RuntimeException('boom'));
        $this->log[] = 'tick';
        $this->loop->tick();

        $this->assertSame(['settled', 'tick', 'rejected boom'], $this->log);
    }

    public function testThrowingOnSettledStillDeliversTheResult(): void
    {
        $result = $this->createResult(static function (): void {
            throw new \RuntimeException('cleanup failed');
        });
        $result->then(function (string $value): void {
            $this->log[] = "fulfilled $value";
        });

        $this->source->resolve('x');
        $this->loop->tick();

        $this->assertSame(['fulfilled x'], $this->log);
    }

    public function testThrowingOnSettledStillDeliversTheRejection(): void
    {
        $result = $this->createResult(static function (): void {
            throw new \RuntimeException('cleanup failed');
        });
        $result->then(null, function (\Throwable $e): void {
            $this->log[] = 'rejected ' . $e->getMessage();
        });

        $this->source->reject(new \RuntimeException('boom'));
        $this->loop->tick();

        $this->assertSame(['rejected boom'], $this->log);
    }

    protected function setUp(): void
    {
        $this->loop = new OnSettledTestLoop();
        $this->source = new Deferred();
    }

    private function createResult(\Closure $onSettled): CompletableResult
    {
        return new CompletableResult(
            $this->createMock(WorkflowContextInterface::class),
            $this->loop,
            $this->source->promise(),
            LoopInterface::ON_TICK,
            $onSettled,
        );
    }
}

final class OnSettledTestLoop implements LoopInterface
{
    use EventEmitterTrait;

    public function tick(): void
    {
        $this->emit(LoopInterface::ON_TICK);
    }

    public function run(): int
    {
        return 0;
    }
}
