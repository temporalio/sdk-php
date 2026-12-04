<?php

declare(strict_types=1);

namespace Temporal\Tests\Unit\Internal\Transport;

use PHPUnit\Framework\TestCase;
use React\Promise\Deferred;
use Temporal\Internal\Events\EventEmitterTrait;
use Temporal\Internal\Support\Facade;
use Temporal\Internal\Transport\CompletableResult;
use Temporal\Worker\LoopInterface;
use Temporal\Workflow\WorkflowContextInterface;

final class CompletableResultAwaiterTestCase extends TestCase
{
    private AwaiterTestLoop $loop;
    private WorkflowContextInterface $context;
    private Deferred $source;
    private CompletableResult $result;
    private array $log = [];

    public function testAwaiterReceivesTheValueOnTheLoopTick(): void
    {
        $this->result->addAwaiter($this->logFulfilled('awaiter'), $this->logRejected('awaiter'));
        $this->source->resolve('x');
        $this->log[] = 'tick';

        $this->loop->tick();

        $this->assertSame(['tick', 'awaiter fulfilled x in context'], $this->log);
    }

    public function testAwaiterReceivesTheRejectionOnTheLoopTick(): void
    {
        $this->result->addAwaiter($this->logFulfilled('awaiter'), $this->logRejected('awaiter'));
        $this->source->reject(new \RuntimeException('boom'));
        $this->log[] = 'tick';

        $this->loop->tick();

        $this->assertSame(['tick', 'awaiter rejected boom in context'], $this->log);
    }

    public function testLateAwaiterAndLateThenReceiveTheValueImmediately(): void
    {
        $this->result->addAwaiter($this->logFulfilled('awaiter'), $this->logRejected('awaiter'));
        $this->source->resolve('x');
        $this->loop->tick();

        $this->result->addAwaiter($this->logFulfilled('late awaiter'), $this->logRejected('late awaiter'));
        $this->result->then($this->logFulfilled('late then'));

        $this->assertSame(
            ['awaiter fulfilled x in context', 'late awaiter fulfilled x in context', 'late then fulfilled x in context'],
            $this->log,
        );
        $this->assertNull(Facade::getCurrentContext());
    }

    public function testThenBeforeAwaiterRunsFirst(): void
    {
        $this->result->then($this->logFulfilled('then'));
        $this->result->addAwaiter($this->logFulfilled('awaiter'), $this->logRejected('awaiter'));
        $this->source->resolve('x');

        $this->loop->tick();

        $this->assertSame(['then fulfilled x in context', 'awaiter fulfilled x in context'], $this->log);
    }

    public function testThenAfterAwaiterRunsSecond(): void
    {
        $this->result->addAwaiter($this->logFulfilled('awaiter'), $this->logRejected('awaiter'));
        $this->result->then($this->logFulfilled('then'));
        $this->source->resolve('x');

        $this->loop->tick();

        $this->assertSame(['awaiter fulfilled x in context', 'then fulfilled x in context'], $this->log);
    }

    protected function setUp(): void
    {
        Facade::setCurrentContext(null);
        $this->loop = new AwaiterTestLoop();
        $this->context = $this->createMock(WorkflowContextInterface::class);
        $this->source = new Deferred();
        $this->result = new CompletableResult(
            $this->context,
            $this->loop,
            $this->source->promise(),
            LoopInterface::ON_TICK,
        );
    }

    private function logFulfilled(string $name): \Closure
    {
        return function (string $value) use ($name): void {
            $this->log[] = "$name fulfilled $value" . $this->contextSuffix();
        };
    }

    private function logRejected(string $name): \Closure
    {
        return function (\Throwable $e) use ($name): void {
            $this->log[] = "$name rejected {$e->getMessage()}" . $this->contextSuffix();
        };
    }

    private function contextSuffix(): string
    {
        return Facade::getCurrentContext() === $this->context ? ' in context' : ' out of context';
    }
}

final class AwaiterTestLoop implements LoopInterface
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
