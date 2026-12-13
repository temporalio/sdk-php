<?php

declare(strict_types=1);

namespace Temporal\Tests\Unit\Testing;

use Temporal\DataConverter\DataConverter;
use Temporal\DataConverter\EncodedValues;
use Temporal\Exception\Failure\ApplicationFailure;
use Temporal\Exception\Failure\ChildWorkflowFailure;
use Temporal\Interceptor\Header;
use Temporal\Internal\Transport\Request\ExecuteChildWorkflow;
use Temporal\Internal\Transport\Request\GetChildWorkflowExecution;
use Temporal\Testing\MockChildWorkflowInterceptor;
use Temporal\Testing\WorkflowMocker;
use Temporal\Tests\TestCase;
use Temporal\Worker\InvocationResult;
use Temporal\Worker\ChildWorkflowInvocationCache\InMemoryChildWorkflowInvocationCache;
use Temporal\Workflow\WorkflowExecution;

use function React\Promise\resolve;

final class MockChildWorkflowInterceptorTestCase extends TestCase
{
    private InMemoryChildWorkflowInvocationCache $cache;
    private WorkflowMocker $mocker;
    private MockChildWorkflowInterceptor $interceptor;

    #[\Testo\Lifecycle\BeforeTest]
    protected function setUp(): void
    {
        $this->cache = new InMemoryChildWorkflowInvocationCache();
        $this->mocker = new WorkflowMocker($this->cache);
        $this->interceptor = new MockChildWorkflowInterceptor($this->cache);
    }

    #[\Testo\Test]
    public function testMockedChildWorkflowResolvesWithoutCallingNext(): void
    {
        $this->mocker->expectCompletion('SimpleWorkflow', 'mocked-result');

        $request = $this->executeChildRequest('SimpleWorkflow');
        $nextCalled = false;

        $result = $this->interceptor->handleOutboundRequest(
            $request,
            static function () use (&$nextCalled) {
                $nextCalled = true;
                return resolve('real-result');
            },
        );

        \Testo\Assert::false($nextCalled);

        $decoded = null;
        EncodedValues::decodePromise($result, 'string')->then(static function ($value) use (&$decoded): void {
            $decoded = $value;
        });

        \Testo\Assert::same($decoded, 'mocked-result');
    }

    #[\Testo\Test]
    public function testAppliedMockIsRecordedForAssertInvoked(): void
    {
        $this->mocker->expectCompletion('SimpleWorkflow', 'mocked-result');
        \Testo\Assert::false($this->mocker->wasInvoked('SimpleWorkflow'));

        $this->interceptor->handleOutboundRequest(
            $this->executeChildRequest('SimpleWorkflow'),
            static fn() => resolve('real-result'),
        );

        $this->mocker->assertInvoked('SimpleWorkflow');
        $this->mocker->assertNotInvoked('OtherWorkflow');
    }

    #[\Testo\Test]
    public function testGetChildWorkflowExecutionResolvesFakeExecutionForMockedChild(): void
    {
        $this->mocker->expectCompletion('SimpleWorkflow', 'mocked-result');

        $executeRequest = $this->executeChildRequest('SimpleWorkflow');
        $this->interceptor->handleOutboundRequest(
            $executeRequest,
            static fn() => \Testo\Assert::fail('next should not be called for mocked child'),
        );

        $getRequest = new GetChildWorkflowExecution($executeRequest);
        $nextCalled = false;

        $started = $this->interceptor->handleOutboundRequest(
            $getRequest,
            static function () use (&$nextCalled) {
                $nextCalled = true;
                return resolve(EncodedValues::fromValues([new WorkflowExecution()]));
            },
        );

        \Testo\Assert::false($nextCalled);

        $execution = null;
        $started->then(static function (EncodedValues $values) use (&$execution): void {
            $execution = $values->getValue(0, WorkflowExecution::class);
        });

        \Testo\Assert::instanceOf($execution, WorkflowExecution::class);
    }

    #[\Testo\Test]
    public function testUnmockedChildWorkflowPassesThrough(): void
    {
        $this->mocker->expectCompletion('MockedWorkflow', 'mocked');

        $executeNextCalled = false;
        $this->interceptor->handleOutboundRequest(
            $this->executeChildRequest('UnmockedWorkflow'),
            static function () use (&$executeNextCalled) {
                $executeNextCalled = true;
                return resolve(EncodedValues::empty());
            },
        );
        \Testo\Assert::true($executeNextCalled);

        $getRequest = new GetChildWorkflowExecution($this->executeChildRequest('UnmockedWorkflow'));
        $getNextCalled = false;
        $this->interceptor->handleOutboundRequest(
            $getRequest,
            static function () use (&$getNextCalled) {
                $getNextCalled = true;
                return resolve(EncodedValues::fromValues([new WorkflowExecution()]));
            },
        );
        \Testo\Assert::true($getNextCalled);
    }

    #[\Testo\Test]
    public function testMockedFailureRejectsResult(): void
    {
        $this->mocker->expectFailure('SimpleWorkflow', new \RuntimeException('child boom'));

        $result = $this->interceptor->handleOutboundRequest(
            $this->executeChildRequest('SimpleWorkflow'),
            static fn() => \Testo\Assert::fail('next should not be called for mocked child'),
        );

        $caught = null;
        $result->then(
            static fn() => \Testo\Assert::fail('mocked failure must reject'),
            static function (\Throwable $error) use (&$caught): void {
                $caught = $error;
            },
        );

        \Testo\Assert::instanceOf($caught, ChildWorkflowFailure::class);

        $execution = $caught->getExecution();
        \Testo\Assert::string($execution->getID())->startsWith('mocked-child-');
        \Testo\Assert::string((string) $execution->getRunID())->startsWith('mocked-run-');

        $cause = $caught->getPrevious();
        \Testo\Assert::instanceOf($cause, ApplicationFailure::class);
        \Testo\Assert::same($cause->getType(), 'RuntimeException');
        \Testo\Assert::same($cause->getOriginalMessage(), 'child boom');
    }

    #[\Testo\Test]
    public function testInvocationResultSurvivesSerializationRoundTrip(): void
    {
        $dataConverter = DataConverter::createDefault();
        $result = InvocationResult::fromValue('payload-value', $dataConverter);

        $restored = \unserialize(\serialize($result));

        \Testo\Assert::instanceOf($restored, InvocationResult::class);
        \Testo\Assert::same($restored->toValue('string', $dataConverter), 'payload-value');
    }

    #[\Testo\Test]
    public function testArgMatchedChildResolvesMatchingCase(): void
    {
        $this->mocker->expectCompletionWhen('SimpleWorkflow', ['A'], 'result-A');
        $this->mocker->expectCompletionWhen('SimpleWorkflow', ['B'], 'result-B');

        \Testo\Assert::same($this->resolveChild('SimpleWorkflow', ['A']), 'result-A');
        \Testo\Assert::same($this->resolveChild('SimpleWorkflow', ['B']), 'result-B');
    }

    #[\Testo\Test]
    public function testArgMatchedChildFallsThroughOnNoMatch(): void
    {
        $this->mocker->expectCompletionWhen('SimpleWorkflow', ['A'], 'result-A');

        $nextCalled = false;
        $this->interceptor->handleOutboundRequest(
            $this->executeChildRequest('SimpleWorkflow', ['Z']),
            static function () use (&$nextCalled) {
                $nextCalled = true;
                return resolve(EncodedValues::empty());
            },
        );

        \Testo\Assert::true($nextCalled);
    }

    private function resolveChild(string $workflowType, array $input): mixed
    {
        $result = $this->interceptor->handleOutboundRequest(
            $this->executeChildRequest($workflowType, $input),
            static fn() => \Testo\Assert::fail('next should not be called for matched child'),
        );

        $decoded = null;
        EncodedValues::decodePromise($result, 'string')->then(static function ($value) use (&$decoded): void {
            $decoded = $value;
        });

        return $decoded;
    }

    private function executeChildRequest(string $workflowType, array $input = ['input']): ExecuteChildWorkflow
    {
        return new ExecuteChildWorkflow(
            $workflowType,
            EncodedValues::fromValues($input),
            [],
            Header::empty(),
        );
    }
}
