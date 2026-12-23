<?php

declare(strict_types=1);

namespace Temporal\Tests\Acceptance\Extra\Workflow\VariadicArguments;

use PHPUnit\Framework\Attributes\Test;
use Temporal\Activity\ActivityInterface;
use Temporal\Activity\ActivityMethod;
use Temporal\Activity\ActivityOptions;
use Temporal\Client\WorkflowStubInterface;
use Temporal\Common\RetryOptions;
use Temporal\Exception\Client\WorkflowUpdateException;
use Temporal\Exception\Failure\ApplicationFailure;
use Temporal\Tests\Acceptance\App\Attribute\Stub;
use Temporal\Tests\Acceptance\App\TestCase;
use Temporal\Workflow;
use Temporal\Workflow\QueryMethod;
use Temporal\Workflow\SignalMethod;
use Temporal\Workflow\UpdateMethod;
use Temporal\Workflow\UpdateValidatorMethod;
use Temporal\Workflow\WorkflowInit;
use Temporal\Workflow\WorkflowInterface;
use Temporal\Workflow\WorkflowMethod;

class VariadicArgumentsTest extends TestCase
{
    #[Test]
    public function workflowMethod(
        #[Stub(
            type: 'Extra_Workflow_VariadicArguments_Run',
            args: ['prefix', new Item('first'), new Item('second')],
        )] WorkflowStubInterface $stub,
    ): void {
        self::assertSame(['prefix', 'first', 'second'], $stub->getResult('array'));
    }

    #[Test]
    public function workflowInit(
        #[Stub(
            type: 'Extra_Workflow_VariadicArguments_Init',
            args: ['prefix', new Item('first'), new Item('second')],
        )] WorkflowStubInterface $stub,
    ): void {
        self::assertSame(['prefix', 'first', 'second'], $stub->getResult('array'));
    }

    #[Test]
    public function activityMethod(
        #[Stub('Extra_Workflow_VariadicArguments_Activity')] WorkflowStubInterface $stub,
    ): void {
        self::assertSame(['first', 'second'], $stub->getResult('array'));
    }

    #[Test]
    public function signalMethod(
        #[Stub('Extra_Workflow_VariadicArguments_Handlers')] WorkflowStubInterface $stub,
    ): void {
        /** @see HandlersWorkflow::signal() */
        $stub->signal('signal', new Item('first'), new Item('second'));
        $stub->signal('exit');

        self::assertSame(['first', 'second'], $stub->getResult('array')['signal']);
    }

    #[Test]
    public function signalClosure(
        #[Stub('Extra_Workflow_VariadicArguments_Handlers')] WorkflowStubInterface $stub,
    ): void {
        $stub->signal('closureSignal', 'prefix', new Item('first'), new Item('second'));
        $stub->signal('exit');

        self::assertSame(['prefix', 'first', 'second'], $stub->getResult('array')['closureSignal']);
    }

    #[Test]
    public function queryMethod(
        #[Stub('Extra_Workflow_VariadicArguments_Handlers')] WorkflowStubInterface $stub,
    ): void {
        /** @see HandlersWorkflow::query() */
        $result = $stub->query('query', new Item('first'), new Item('second'));

        self::assertSame(['first', 'second'], $result->getValue(0, 'array'));
    }

    #[Test]
    public function queryClosure(
        #[Stub('Extra_Workflow_VariadicArguments_Handlers')] WorkflowStubInterface $stub,
    ): void {
        $result = $stub->query('closureQuery', 'prefix', new Item('first'), new Item('second'));

        self::assertSame(['prefix', 'first', 'second'], $result->getValue(0, 'array'));
    }

    #[Test]
    public function updateMethod(
        #[Stub('Extra_Workflow_VariadicArguments_Handlers')] WorkflowStubInterface $stub,
    ): void {
        /** @see HandlersWorkflow::update() */
        $result = $stub->update('update', new Item('first'), new Item('second'));

        self::assertSame(['first', 'second'], $result->getValue(0, 'array'));
    }

    #[Test]
    public function updateClosure(
        #[Stub('Extra_Workflow_VariadicArguments_Handlers')] WorkflowStubInterface $stub,
    ): void {
        $result = $stub->update('closureUpdate', 'prefix', new Item('first'), new Item('second'));

        self::assertSame(['prefix', 'first', 'second'], $result->getValue(0, 'array'));
    }

    #[Test]
    public function updateValidatorMethod(
        #[Stub('Extra_Workflow_VariadicArguments_Handlers')] WorkflowStubInterface $stub,
    ): void {
        try {
            /** @see HandlersWorkflow::validateUpdate() */
            $stub->update('validatedUpdate', new Item('first'), new Item('rejected'));
            self::fail('The validator must reject the update.');
        } catch (WorkflowUpdateException $e) {
            $failure = $e->getPrevious();
            self::assertInstanceOf(ApplicationFailure::class, $failure);
            self::assertSame('Rejected item: rejected', $failure->getOriginalMessage());
        }
    }

    #[Test]
    public function updateValidatorClosure(
        #[Stub('Extra_Workflow_VariadicArguments_Handlers')] WorkflowStubInterface $stub,
    ): void {
        try {
            $stub->update('closureValidatedUpdate', 'prefix', new Item('first'), new Item('rejected'));
            self::fail('The validator must reject the update.');
        } catch (WorkflowUpdateException $e) {
            $failure = $e->getPrevious();
            self::assertInstanceOf(ApplicationFailure::class, $failure);
            self::assertSame('Rejected item: rejected', $failure->getOriginalMessage());
        }
    }
}

final class Item
{
    public function __construct(
        public string $name,
    ) {}

    public static function names(Item ...$items): array
    {
        return \array_map(static fn(Item $item): string => $item->name, $items);
    }

    public static function validate(Item ...$items): void
    {
        foreach ($items as $item) {
            if ($item->name === 'rejected') {
                throw new \InvalidArgumentException("Rejected item: {$item->name}");
            }
        }
    }
}

#[WorkflowInterface]
class RunWorkflow
{
    #[WorkflowMethod(name: 'Extra_Workflow_VariadicArguments_Run')]
    public function handle(string $prefix, Item ...$items): array
    {
        return [$prefix, ...Item::names(...$items)];
    }
}

#[WorkflowInterface]
class InitWorkflow
{
    private array $initArguments;

    #[WorkflowInit]
    public function __construct(string $prefix, Item ...$items)
    {
        $this->initArguments = [$prefix, ...Item::names(...$items)];
    }

    #[WorkflowMethod(name: 'Extra_Workflow_VariadicArguments_Init')]
    public function handle(string $prefix, Item ...$items): array
    {
        return $this->initArguments;
    }
}

#[WorkflowInterface]
class ActivityWorkflow
{
    #[WorkflowMethod(name: 'Extra_Workflow_VariadicArguments_Activity')]
    public function handle(): array
    {
        return Workflow::newActivityStub(
            TestActivity::class,
            ActivityOptions::new()
                ->withScheduleToCloseTimeout(10)
                ->withRetryOptions(RetryOptions::new()->withMaximumAttempts(1)),
        )->names(new Item('first'), new Item('second'));
    }
}

#[ActivityInterface(prefix: 'Extra_Workflow_VariadicArguments.')]
class TestActivity
{
    #[ActivityMethod]
    public function names(Item ...$items): array
    {
        return Item::names(...$items);
    }
}

#[WorkflowInterface]
class HandlersWorkflow
{
    private array $signal = [];
    private array $closureSignal = [];
    private bool $exit = false;

    public function __construct()
    {
        Workflow::registerSignal('closureSignal', function (string $prefix, Item ...$items): void {
            $this->closureSignal = [$prefix, ...Item::names(...$items)];
        });
        Workflow::registerQuery(
            'closureQuery',
            static fn(string $prefix, Item ...$items): array => [$prefix, ...Item::names(...$items)],
        );
        Workflow::registerUpdate(
            'closureUpdate',
            static fn(string $prefix, Item ...$items): array => [$prefix, ...Item::names(...$items)],
        );
        Workflow::registerUpdate(
            'closureValidatedUpdate',
            static fn(string $prefix, Item ...$items): array => [$prefix, ...Item::names(...$items)],
            static fn(string $prefix, Item ...$items) => Item::validate(...$items),
        );
    }

    #[WorkflowMethod(name: 'Extra_Workflow_VariadicArguments_Handlers')]
    public function handle(): array
    {
        Workflow::await(fn(): bool => $this->exit);

        return [
            'signal' => $this->signal,
            'closureSignal' => $this->closureSignal,
        ];
    }

    #[SignalMethod]
    public function signal(Item ...$items): void
    {
        $this->signal = Item::names(...$items);
    }

    #[QueryMethod]
    public function query(Item ...$items): array
    {
        return Item::names(...$items);
    }

    #[UpdateMethod]
    public function update(Item ...$items): array
    {
        return Item::names(...$items);
    }

    #[UpdateMethod]
    public function validatedUpdate(Item ...$items): array
    {
        return Item::names(...$items);
    }

    #[UpdateValidatorMethod(forUpdate: 'validatedUpdate')]
    public function validateUpdate(Item ...$items): void
    {
        Item::validate(...$items);
    }

    #[SignalMethod]
    public function exit(): void
    {
        $this->exit = true;
    }
}
