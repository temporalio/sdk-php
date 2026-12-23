<?php

declare(strict_types=1);

namespace Temporal\Tests\Acceptance\Extra\Workflow\PromiseIterable;

use PHPUnit\Framework\Attributes\Test;
use React\Promise\PromiseInterface;
use Temporal\Activity\ActivityInterface;
use Temporal\Activity\ActivityMethod;
use Temporal\Activity\ActivityOptions;
use Temporal\Client\WorkflowStubInterface;
use Temporal\Promise;
use Temporal\Tests\Acceptance\App\Attribute\Stub;
use Temporal\Tests\Acceptance\App\TestCase;
use Temporal\Workflow;
use Temporal\Workflow\WorkflowInterface;
use Temporal\Workflow\WorkflowMethod;

class PromiseIterableTest extends TestCase
{
    #[Test]
    public function allWaitsForGenerator(
        #[Stub('Extra_Workflow_PromiseIterable', args: ['all', 'generator'])]
        WorkflowStubInterface $stub,
    ): void {
        self::assertSame(['first' => 2, 'second' => 3], $stub->getResult('array'));
    }

    #[Test]
    public function allWaitsForIterator(
        #[Stub('Extra_Workflow_PromiseIterable', args: ['all', 'iterator'])]
        WorkflowStubInterface $stub,
    ): void {
        self::assertSame(['first' => 2, 'second' => 3], $stub->getResult('array'));
    }

    #[Test]
    public function mapWaitsForGenerator(
        #[Stub('Extra_Workflow_PromiseIterable', args: ['map', 'generator'])]
        WorkflowStubInterface $stub,
    ): void {
        self::assertSame(['first' => 20, 'second' => 30], $stub->getResult('array'));
    }

    #[Test]
    public function mapWaitsForIterator(
        #[Stub('Extra_Workflow_PromiseIterable', args: ['map', 'iterator'])]
        WorkflowStubInterface $stub,
    ): void {
        self::assertSame(['first' => 20, 'second' => 30], $stub->getResult('array'));
    }

    #[Test]
    public function someWaitsForGenerator(
        #[Stub('Extra_Workflow_PromiseIterable', args: ['some', 'generator'])]
        WorkflowStubInterface $stub,
    ): void {
        $result = $stub->getResult('array');
        \ksort($result);

        self::assertSame(['first' => 2, 'second' => 3], $result);
    }

    #[Test]
    public function someWaitsForIterator(
        #[Stub('Extra_Workflow_PromiseIterable', args: ['some', 'iterator'])]
        WorkflowStubInterface $stub,
    ): void {
        $result = $stub->getResult('array');
        \ksort($result);

        self::assertSame(['first' => 2, 'second' => 3], $result);
    }

    #[Test]
    public function reduceWaitsForGenerator(
        #[Stub('Extra_Workflow_PromiseIterable', args: ['reduce', 'generator'])]
        WorkflowStubInterface $stub,
    ): void {
        self::assertSame(6, $stub->getResult('int'));
    }

    #[Test]
    public function reduceWaitsForIterator(
        #[Stub('Extra_Workflow_PromiseIterable', args: ['reduce', 'iterator'])]
        WorkflowStubInterface $stub,
    ): void {
        self::assertSame(6, $stub->getResult('int'));
    }

    #[Test]
    public function allWaitsForGeneratorWithRepeatedKeys(
        #[Stub('Extra_Workflow_PromiseIterable_RepeatedKeys')]
        WorkflowStubInterface $stub,
    ): void {
        self::assertSame([2, 3], $stub->getResult('array'));
    }
}

#[WorkflowInterface]
class TestWorkflow
{
    #[WorkflowMethod('Extra_Workflow_PromiseIterable')]
    public function run(string $operation, string $input): array|int
    {
        $echo = echoAsync(...);
        $promises = $input === 'generator'
            ? (static function () use ($echo): \Generator {
                yield 'first' => $echo(2);
                yield 'second' => $echo(3);
            })()
            : new \ArrayIterator(['first' => $echo(2), 'second' => $echo(3)]);

        return Workflow::await(match ($operation) {
            'all' => Promise::all($promises),
            'map' => Promise::map($promises, static fn(int $value): int => $value * 10),
            'some' => Promise::some($promises, 2),
            'reduce' => Promise::reduce($promises, static fn(int $carry, int $value): int => $carry + $value, 1),
        });
    }
}

#[WorkflowInterface]
class RepeatedKeysWorkflow
{
    #[WorkflowMethod('Extra_Workflow_PromiseIterable_RepeatedKeys')]
    public function run(): array
    {
        $echo = echoAsync(...);

        return Workflow::await(Promise::all((static function () use ($echo): \Generator {
            yield from [$echo(2)];
            yield from [$echo(3)];
        })()));
    }
}

#[ActivityInterface(prefix: 'Extra_Workflow_PromiseIterable.')]
class TestActivity
{
    #[ActivityMethod]
    public function echo(int $value): int
    {
        return $value;
    }
}

function echoAsync(int $value): PromiseInterface
{
    $activity = Workflow::newActivityStub(TestActivity::class, ActivityOptions::new()->withStartToCloseTimeout(10));

    return Workflow::async(static fn(): int => $activity->echo($value));
}
