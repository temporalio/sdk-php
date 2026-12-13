<?php

declare(strict_types=1);

namespace Schedule\Action;

use Temporal\Client\Schedule\Action\StartWorkflowAction;
use Temporal\Common\IdReusePolicy as WorkflowIdReusePolicy;
use Temporal\Common\RetryOptions;
use Temporal\DataConverter\EncodedCollection;
use Temporal\DataConverter\EncodedValues;
use Temporal\Workflow\WorkflowType;

#[\Testo\Codecov\Covers(\Temporal\Client\Schedule\Action\StartWorkflowAction::class)]
class StartWorkflowActionTestCase
{
    #[\Testo\Test]
    public function testWithWorkflowTypeString(): void
    {
        $init = StartWorkflowAction::new('TestWorkflow');
        $new = $init->withWorkflowType('NewWorkflow');

        \Testo\Assert::notSame($new, $init, 'immutable method clones object');
        \Testo\Assert::same($init->workflowType->name, 'TestWorkflow', 'init value was not changed');
        \Testo\Assert::same($new->workflowType->name, 'NewWorkflow');
    }

    #[\Testo\Test]
    public function testWithWorkflowTypeObject(): void
    {
        $init = StartWorkflowAction::new('TestWorkflow');
        $wf = new WorkflowType();
        $wf->name = 'NewWorkflow';
        $new = $init->withWorkflowType($wf);

        \Testo\Assert::notSame($new, $init, 'immutable method clones object');
        \Testo\Assert::same($init->workflowType->name, 'TestWorkflow', 'init value was not changed');
        \Testo\Assert::same($new->workflowType->name, 'NewWorkflow');
        \Testo\Assert::same($new->workflowType, $wf);
    }

    #[\Testo\Test]
    public function testWithWorkflowId(): void
    {
        $init = StartWorkflowAction::new('TestWorkflow');
        $initId = $init->workflowId;
        $new = $init->withWorkflowId('workflow-id');

        \Testo\Assert::notSame($new, $init, 'immutable method clones object');
        \Testo\Assert::same($init->workflowId, $initId, 'init value was not changed');
        \Testo\Assert::same($new->workflowId, 'workflow-id');
    }

    #[\Testo\Test]
    public function testWithEmptyWorkflowId(): void
    {
        $init = StartWorkflowAction::new('TestWorkflow')->withWorkflowId('test-id');

        \Testo\Expect::exception(\InvalidArgumentException::class);

        $init->withWorkflowId('');
    }

    #[\Testo\Test]
    public function testWithTaskQueue(): void
    {
        $init = StartWorkflowAction::new('TestWorkflow');
        $new = $init->withTaskQueue('task-queue');

        \Testo\Assert::notSame($new, $init, 'immutable method clones object');
        \Testo\Assert::same($init->taskQueue->name, 'default', 'init value was not changed');
        \Testo\Assert::same($new->taskQueue->name, 'task-queue');
    }

    #[\Testo\Data\DataProvider('provideInput')]
    #[\Testo\Test]
    public function testWithInput(mixed $input, array $expect, mixed $initInput = null, array $initExpect = []): void
    {
        $init = StartWorkflowAction::new('TestWorkflow');
        $initInput === null or $init = $init->withInput($initInput);

        $new = $init->withInput($input);

        \Testo\Assert::notSame($new, $init, 'immutable method clones object');
        \Testo\Assert::count($init->input, \count($initExpect), 'init value was not changed');
        \Testo\Assert::same($init->input->getValues(), $initExpect, 'init value was not changed');
        \Testo\Assert::count($new->input, \count($expect));
        \Testo\Assert::same($new->input->getValues(), $expect);
    }

    public static function provideInput(): iterable
    {
        yield 'array' => [['foo', 'bar'], ['foo', 'bar']];
        yield 'encoded-vals' => [EncodedValues::fromValues(['foo', 'bar']), ['foo', 'bar']];
        yield 'change-array' => [['foo', 'bar'], ['foo', 'bar'], ['baz', 'qux'], ['baz', 'qux']];
        yield 'change-encoded-vals' => [
            EncodedValues::fromValues(['foo', 'bar']),
            ['foo', 'bar'],
            ['baz', 'qux'],
            ['baz', 'qux'],
        ];
    }

    public static function provideTimeouts(): iterable
    {
        yield 'string' => ['PT15S', '0/0/0/0/0/15'];
        yield 'int' => [15, '0/0/0/0/0/15'];
        yield 'date-interval' => [new \DateInterval('PT15S'), '0/0/0/0/0/15'];
        yield 'change-string' => ['PT15S', '0/0/0/0/0/15', 'PT20S', '0/0/0/0/0/20'];
        yield 'change-int' => [15, '0/0/0/0/0/15', 20, '0/0/0/0/0/20'];
        yield 'change-date-interval' => [
            new \DateInterval('PT15S'),
            '0/0/0/0/0/15',
            new \DateInterval('PT20S'),
            '0/0/0/0/0/20',
        ];
    }

    #[\Testo\Data\DataProvider('provideTimeouts')]
    #[\Testo\Test]
    public function testWithWorkflowExecutionTimeout(
        mixed $timeout,
        string $expect,
        mixed $initTimeout = null,
        string $initExpect = '0/0/0/0/0/0',
    ): void {
        $init = StartWorkflowAction::new('TestWorkflow');
        $initTimeout === null or $init = $init->withWorkflowExecutionTimeout($initTimeout);

        $new = $init->withWorkflowExecutionTimeout($timeout);

        \Testo\Assert::notSame($new, $init, 'immutable method clones object');
        \Testo\Assert::same($init->workflowExecutionTimeout->format('%y/%m/%d/%h/%i/%s'), $initExpect);
        \Testo\Assert::same($new->workflowExecutionTimeout->format('%y/%m/%d/%h/%i/%s'), $expect);
    }

    #[\Testo\Data\DataProvider('provideTimeouts')]
    #[\Testo\Test]
    public function testWithWorkflowRunTimeout(
        mixed $timeout,
        string $expect,
        mixed $initTimeout = null,
        string $initExpect = '0/0/0/0/0/0',
    ): void {
        $init = StartWorkflowAction::new('TestWorkflow');
        $initTimeout === null or $init = $init->withWorkflowRunTimeout($initTimeout);

        $new = $init->withWorkflowRunTimeout($timeout);

        \Testo\Assert::notSame($new, $init, 'immutable method clones object');
        \Testo\Assert::same($init->workflowRunTimeout->format('%y/%m/%d/%h/%i/%s'), $initExpect);
        \Testo\Assert::same($new->workflowRunTimeout->format('%y/%m/%d/%h/%i/%s'), $expect);
    }

    #[\Testo\Data\DataProvider('provideTimeouts')]
    #[\Testo\Test]
    public function testWithWorkflowTaskTimeout(
        mixed $timeout,
        string $expect,
        mixed $initTimeout = null,
        string $initExpect = '0/0/0/0/0/0',
    ): void {
        $init = StartWorkflowAction::new('TestWorkflow');
        $initTimeout === null or $init = $init->withWorkflowTaskTimeout($initTimeout);

        $new = $init->withWorkflowTaskTimeout($timeout);

        \Testo\Assert::notSame($new, $init, 'immutable method clones object');
        \Testo\Assert::same($init->workflowTaskTimeout->format('%y/%m/%d/%h/%i/%s'), $initExpect);
        \Testo\Assert::same($new->workflowTaskTimeout->format('%y/%m/%d/%h/%i/%s'), $expect);
    }

    #[\Testo\Test]
    public function testWithWorkflowIdReusePolicy(): void
    {
        $init = StartWorkflowAction::new('TestWorkflow');
        $new = $init->withWorkflowIdReusePolicy(WorkflowIdReusePolicy::AllowDuplicate);

        \Testo\Assert::notSame($new, $init, 'immutable method clones object');
        \Testo\Assert::same($init->workflowIdReusePolicy, WorkflowIdReusePolicy::Unspecified);
        \Testo\Assert::same($new->workflowIdReusePolicy, WorkflowIdReusePolicy::AllowDuplicate);
    }

    #[\Testo\Test]
    public function testWithRetryPolicy(): void
    {
        $init = StartWorkflowAction::new('TestWorkflow');
        $new = $init->withRetryPolicy(RetryOptions::new()->withMaximumAttempts(10));

        \Testo\Assert::notSame($new, $init, 'immutable method clones object');
        \Testo\Assert::notSame($new->retryPolicy, $init->retryPolicy);
        \Testo\Assert::same($init->retryPolicy->maximumAttempts, 0);
        \Testo\Assert::same($new->retryPolicy->maximumAttempts, 10);
    }

    public static function provideEncodedValues(): iterable
    {
        yield 'array' => [['foo' => 'bar'], ['foo' => 'bar']];
        yield 'generator' => [(static fn() => yield from ['foo' => 'bar'])(), ['foo' => 'bar']];
        yield 'encoded collection' => [EncodedCollection::fromValues(['foo' => 'bar']), ['foo' => 'bar']];
        yield 'change array' => [['foo' => 'bar'], ['foo' => 'bar'], ['baz' => 'qux'], ['baz' => 'qux']];
        yield 'change generator' => [
            (static fn() => yield from ['foo' => 'bar'])(),
            ['foo' => 'bar'],
            (static fn() => yield from ['baz' => 'qux'])(),
            ['baz' => 'qux'],
        ];
        yield 'change encoded collection' => [
            EncodedCollection::fromValues(['foo' => 'bar']),
            ['foo' => 'bar'],
            EncodedCollection::fromValues(['baz' => 'qux']),
            ['baz' => 'qux'],
        ];
        yield 'clear' => [[], [], ['foo' => 'bar'], ['foo' => 'bar']];
    }

    #[\Testo\Data\DataProvider('provideEncodedValues')]
    #[\Testo\Test]
    public function testWithMemo(mixed $values, array $expect, mixed $initValues = null, array $initExpect = []): void
    {
        $init = StartWorkflowAction::new('TestWorkflow');
        $initValues === null or $init = $init->withMemo($initValues);

        $new = $init->withMemo($values);

        \Testo\Assert::notSame($new, $init, 'immutable method clones object');
        \Testo\Assert::count($init->memo, \count($initExpect), 'init value was not changed');
        \Testo\Assert::same($init->memo->getValues(), $initExpect, 'init value was not changed');
        \Testo\Assert::count($new->memo, \count($expect));
        \Testo\Assert::same($new->memo->getValues(), $expect);
    }

    #[\Testo\Data\DataProvider('provideEncodedValues')]
    #[\Testo\Test]
    public function testWithSearchAttributes(mixed $values, array $expect, mixed $initValues = null, array $initExpect = []): void
    {
        $init = StartWorkflowAction::new('TestWorkflow');
        $initValues === null or $init = $init->withSearchAttributes($initValues);

        $new = $init->withSearchAttributes($values);

        \Testo\Assert::notSame($new, $init, 'immutable method clones object');
        \Testo\Assert::count($init->searchAttributes, \count($initExpect), 'init value was not changed');
        \Testo\Assert::same($init->searchAttributes->getValues(), $initExpect, 'init value was not changed');
        \Testo\Assert::count($new->searchAttributes, \count($expect));
        \Testo\Assert::same($new->searchAttributes->getValues(), $expect);
    }
}
