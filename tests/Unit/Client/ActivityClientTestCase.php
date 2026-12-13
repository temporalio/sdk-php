<?php

declare(strict_types=1);

namespace Temporal\Tests\Unit\Client;

use Temporal\Api\Activity\V1\ActivityExecutionInfo;
use Temporal\Api\Activity\V1\ActivityExecutionOutcome;
use Temporal\Api\Common\V1\ActivityType;
use Temporal\Api\Failure\V1\ApplicationFailureInfo;
use Temporal\Api\Failure\V1\Failure;
use Temporal\Api\Workflowservice\V1\DescribeActivityExecutionResponse;
use Temporal\Api\Workflowservice\V1\PollActivityExecutionResponse;
use Temporal\Api\Workflowservice\V1\StartActivityExecutionRequest;
use Temporal\Api\Workflowservice\V1\StartActivityExecutionResponse;
use Temporal\Client\Activity\ActivityHandle;
use Temporal\Client\Activity\StartActivityOptions;
use Temporal\Client\ActivityClient;
use Temporal\Client\GRPC\ServiceClientInterface;
use Temporal\Common\ActivityIdConflictPolicy;
use Temporal\DataConverter\DataConverter;
use Temporal\DataConverter\EncodedValues;
use Temporal\Exception\Client\ActivityFailedException;
use Temporal\Exception\Failure\ApplicationFailure;
use Temporal\Api\Enums\V1\RetryState;
use Temporal\Api\Workflowservice\V1\CountActivityExecutionsRequest;
use Temporal\Api\Workflowservice\V1\CountActivityExecutionsResponse;
use Temporal\Api\Workflowservice\V1\DescribeActivityExecutionRequest;
use Temporal\Api\Workflowservice\V1\RequestCancelActivityExecutionRequest;
use Temporal\Api\Workflowservice\V1\RequestCancelActivityExecutionResponse;
use Temporal\Api\Workflowservice\V1\TerminateActivityExecutionResponse;
use Temporal\Client\Activity\ActivityExecutionDescription;
use Temporal\Client\ClientOptions;
use Temporal\Client\GRPC\Context;
use Temporal\Client\GRPC\StatusCode;
use Temporal\DataConverter\ValuesInterface;
use Temporal\Exception\Client\ActivityNotFoundException;
use Temporal\Exception\Client\ServiceClientException;
use Temporal\Exception\Client\TimeoutException;
use Temporal\Interceptor\ActivityClient\CancelInput;
use Temporal\Interceptor\ActivityClient\DescribeInput;
use Temporal\Interceptor\ActivityClient\GetResultInput;
use Temporal\Interceptor\ActivityClient\StartInput;
use Temporal\Interceptor\ActivityClient\StartOutput;
use Temporal\Interceptor\ActivityClient\TerminateInput;
use Temporal\Interceptor\ActivityClientCallsInterceptor;
use Temporal\Interceptor\SimplePipelineProvider;
use Temporal\Interceptor\Trait\ActivityClientCallsInterceptorTrait;
use Temporal\Plugin\ClientPluginContext;
use Temporal\Plugin\ClientPluginInterface;
use Temporal\Plugin\ClientPluginTrait;
use Temporal\Plugin\PluginRegistry;
use Temporal\Tests\TestCase;

#[\Testo\Codecov\Covers(ActivityClient::class)]
#[\Testo\Codecov\Covers(ActivityHandle::class)]
final class ActivityClientTestCase extends TestCase
{
    public static function provideInvalidOptions(): iterable
    {
        $valid = StartActivityOptions::new()
            ->withId('activity-id')
            ->withTaskQueue('queue')
            ->withStartToCloseTimeout(10);

        yield 'no id' => [StartActivityOptions::new()->withTaskQueue('queue')->withStartToCloseTimeout(10)];
        yield 'no task queue' => [StartActivityOptions::new()->withId('activity-id')->withStartToCloseTimeout(10)];
        yield 'no timeouts' => [$valid->withStartToCloseTimeout(0)];
    }

    #[\Testo\Test]
    public function testStartBuildsRequest(): void
    {
        $captured = new \ArrayObject();
        $client = \JMac\Testing\Double::for(ServiceClientInterface::class);
        $client->allows('withContext')->returns($client);
        $client->expects('StartActivityExecution')->times(1)->resolves(static function (StartActivityExecutionRequest $request) use ($captured) {
            $captured['request'] = $request;
            return (new StartActivityExecutionResponse())->setRunId('run-id');
        });

        $handle = ActivityClient::create($client)->start(
            'type',
            StartActivityOptions::new()
                ->withId('activity-id')
                ->withTaskQueue('queue')
                ->withScheduleToCloseTimeout(30)
                ->withIdConflictPolicy(ActivityIdConflictPolicy::UseExisting)
                ->withStaticSummary('summary'),
            'arg',
            42,
        );

        $request = $captured['request'];
        \Testo\Assert::same($request->getActivityId(), 'activity-id');
        \Testo\Assert::same($request->getActivityType()->getName(), 'type');
        \Testo\Assert::same($request->getTaskQueue()->getName(), 'queue');
        \Testo\Assert::same((int) $request->getScheduleToCloseTimeout()->getSeconds(), 30);
        \Testo\Assert::same($request->getIdConflictPolicy(), ActivityIdConflictPolicy::UseExisting->value);
        \Testo\Assert::same(DataConverter::createDefault()->fromPayload($request->getUserMetadata()->getSummary(), 'string'), 'summary');
        \Testo\Assert::same(EncodedValues::fromPayloads($request->getInput(), DataConverter::createDefault())->getValues(), ['arg', 42]);
        \Testo\Assert::same($handle->getID(), 'activity-id');
        \Testo\Assert::same($handle->getRunID(), 'run-id');
    }

    #[\Testo\Data\DataProvider('provideInvalidOptions')]
    #[\Testo\Test]
    public function testStartRejectsInvalidOptions(StartActivityOptions $options): void
    {
        $client = \JMac\Testing\Double::for(ServiceClientInterface::class);
        $client->allows('withContext')->returns($client);
        $client->expects('StartActivityExecution')->never();

        \Testo\Expect::exception(\InvalidArgumentException::class);

        ActivityClient::create($client)->start('type', $options);
    }

    #[\Testo\Test]
    public function testGetResultPollsUntilOutcome(): void
    {
        $client = \JMac\Testing\Double::for(ServiceClientInterface::class);
        $client->allows('withContext')->returns($client);
        $client->allows('DescribeActivityExecution')->returns(self::describeResponse());
        $client->expects('PollActivityExecution')->times(2)->returns(new PollActivityExecutionResponse(), (new PollActivityExecutionResponse())->setOutcome(
            (new ActivityExecutionOutcome())->setResult(
                EncodedValues::fromValues(['done'], DataConverter::createDefault())->toPayloads(),
            ),
        ));

        $result = ActivityClient::create($client)->getHandle('activity-id', 'run-id')->getResult('string');

        \Testo\Assert::same($result, 'done');
    }

    #[\Testo\Test]
    public function testGetResultThrowsOnFailure(): void
    {
        $client = \JMac\Testing\Double::for(ServiceClientInterface::class);
        $client->allows('withContext')->returns($client);
        $client->allows('DescribeActivityExecution')->returns(self::describeResponse());
        $client->allows('PollActivityExecution')->returns((new PollActivityExecutionResponse())->setRunId('run-id')->setOutcome(
            (new ActivityExecutionOutcome())->setRetryState(RetryState::RETRY_STATE_MAXIMUM_ATTEMPTS_REACHED)->setFailure(
                (new Failure())
                    ->setMessage('boom')
                    ->setApplicationFailureInfo((new ApplicationFailureInfo())->setType('TestError')),
            ),
        ));

        try {
            ActivityClient::create($client)->getHandle('activity-id', 'run-id')->getResult();
            \Testo\Assert::fail('Expected ActivityFailedException');
        } catch (ActivityFailedException $e) {
            \Testo\Assert::same($e->activityId, 'activity-id');
            \Testo\Assert::same($e->runId, 'run-id');
            \Testo\Assert::same($e->retryState, RetryState::RETRY_STATE_MAXIMUM_ATTEMPTS_REACHED);
            \Testo\Assert::instanceOf($e->getPrevious(), ApplicationFailure::class);
            \Testo\Assert::same($e->getPrevious()->getType(), 'TestError');
        }
    }

    #[\Testo\Test]
    public function testStartSendsInterceptorHeaderAndCallsInterceptors(): void
    {
        $captured = new \ArrayObject();
        $client = $this->mockClient();
        $client->allows('StartActivityExecution')->resolves(static function (StartActivityExecutionRequest $request) use ($captured) {
            $captured['start'] = $request;
            return (new StartActivityExecutionResponse())->setRunId('run-id');
        });
        $client->allows('PollActivityExecution')->returns(self::resultResponse('run-id', ['done']));
        $client->allows('DescribeActivityExecution')->returns(self::describeResponse());
        $client->allows('RequestCancelActivityExecution')->returns(new RequestCancelActivityExecutionResponse());
        $client->allows('TerminateActivityExecution')->returns(new TerminateActivityExecutionResponse());
        $interceptor = new RecordingInterceptor();

        $handle = ActivityClient::create($client, interceptorProvider: new SimplePipelineProvider([$interceptor]))
            ->start('type', self::validOptions());
        $handle->getResult();
        $handle->describe();
        $handle->cancel('stop');
        $handle->terminate('stop');

        \Testo\Assert::same($interceptor->calls, ['start', 'getResult', 'describe', 'cancel', 'terminate']);
        $header = $captured['start']->getHeader();
        \Testo\Assert::notNull($header);
        \Testo\Assert::same(DataConverter::createDefault()->fromPayload($header->getFields()['trace'], 'string'), 'traced');
    }

    #[\Testo\Test]
    public function testClientPluginConfiguresOptionsAndInterceptors(): void
    {
        $captured = new \ArrayObject();
        $client = $this->mockClient();
        $client->allows('StartActivityExecution')->resolves(static function (StartActivityExecutionRequest $request) use ($captured) {
            $captured['start'] = $request;
            return (new StartActivityExecutionResponse())->setRunId('run-id');
        });
        $interceptor = new RecordingInterceptor();
        $plugin = new class($interceptor) implements ClientPluginInterface {
            use ClientPluginTrait;

            public function __construct(private readonly RecordingInterceptor $interceptor) {}

            public function getName(): string
            {
                return 'test.activity-client';
            }

            public function configureClient(ClientPluginContext $context, callable $next): void
            {
                $context->setClientOptions((new ClientOptions())->withNamespace('plugin-namespace'));
                $context->addInterceptor($this->interceptor);
                $next($context);
            }
        };

        ActivityClient::create($client, pluginRegistry: new PluginRegistry([$plugin]))
            ->start('type', self::validOptions());

        \Testo\Assert::same($captured['start']->getNamespace(), 'plugin-namespace');
        \Testo\Assert::same($interceptor->calls, ['start']);
    }

    #[\Testo\Test]
    public function testStartTurnsEmptyRunIdIntoNull(): void
    {
        $client = $this->mockClient();
        $client->allows('StartActivityExecution')->returns(new StartActivityExecutionResponse());

        $handle = ActivityClient::create($client)->start('type', self::validOptions());

        \Testo\Assert::null($handle->getRunID());
    }

    #[\Testo\Test]
    public function testDescribeRequestsHeartbeatDetailsAndLastFailure(): void
    {
        $captured = new \ArrayObject();
        $client = $this->mockClient();
        $client->allows('DescribeActivityExecution')->resolves(static function (DescribeActivityExecutionRequest $request) use ($captured) {
            $captured['describe'] = $request;
            return self::describeResponse();
        });

        ActivityClient::create($client)->getHandle('activity-id', 'run-id')->describe();

        \Testo\Assert::true($captured['describe']->getIncludeHeartbeatDetails());
        \Testo\Assert::true($captured['describe']->getIncludeLastFailure());
    }

    #[\Testo\Test]
    public function testGetResultReturnsNullForEmptyPayloads(): void
    {
        $client = $this->mockClient();
        $client->allows('DescribeActivityExecution')->returns(self::describeResponse());
        $client->allows('PollActivityExecution')->returns(self::resultResponse('run-id', []));

        \Testo\Assert::null(ActivityClient::create($client)->getHandle('activity-id', 'run-id')->getResult('string'));
    }

    #[\Testo\Test]
    public function testGetResultPollsAgainAfterPollTimeout(): void
    {
        $client = $this->mockClient();
        $client->allows('DescribeActivityExecution')->returns(self::describeResponse());
        $pollCalls = 0;
        $client->expects('PollActivityExecution')->times(2)->resolves(static function () use (&$pollCalls) {
            if ($pollCalls++ === 0) {
                throw new TimeoutException('poll timeout');
            }
            return self::resultResponse('run-id', ['done']);
        });

        \Testo\Assert::same(ActivityClient::create($client)->getHandle('activity-id')->getResult('string'), 'done');
    }

    #[\Testo\Test]
    public function testSerializationContextUsesPolledRunId(): void
    {
        $captured = new \ArrayObject();
        $client = $this->mockClient();
        $client->allows('PollActivityExecution')->returns(self::resultResponse('run-2', ['done']));
        $client->allows('DescribeActivityExecution')->resolves(static function (DescribeActivityExecutionRequest $request) use ($captured) {
            $captured['describe'] = $request;
            return self::describeResponse();
        });

        ActivityClient::create($client)->getHandle('activity-id')->getResult();

        \Testo\Assert::same($captured['describe']->getRunId(), 'run-2');
    }

    #[\Testo\Test]
    public function testHandleWithoutRunIdReadsContextOfEachRun(): void
    {
        $describedRuns = new \ArrayObject();
        $client = $this->mockClient();
        $client->allows('PollActivityExecution')->returns(self::resultResponse('run-1', ['first']), self::resultResponse('run-2', ['second']));
        $client->allows('DescribeActivityExecution')->resolves(static function (DescribeActivityExecutionRequest $request) use ($describedRuns) {
            $describedRuns[] = $request->getRunId();
            return self::describeResponse();
        });

        $handle = ActivityClient::create($client)->getHandle('activity-id');
        $handle->getResult();
        $handle->getResult();

        \Testo\Assert::same($describedRuns->getArrayCopy(), ['run-1', 'run-2']);
    }

    #[\Testo\Test]
    public function testHandleWithRunIdReadsContextOnce(): void
    {
        $client = $this->mockClient();
        $client->allows('PollActivityExecution')->returns(self::resultResponse('run-id', ['done']));
        $client->expects('DescribeActivityExecution')->times(1)->returns(self::describeResponse());

        $handle = ActivityClient::create($client)->getHandle('activity-id', 'run-id');
        $handle->getResult();
        $handle->getResult();
    }

    #[\Testo\Test]
    public function testGetResultPausesBetweenEmptyPollsNearDeadline(): void
    {
        $polls = new \ArrayObject();
        $client = $this->mockClient();
        $client->allows('PollActivityExecution')->resolves(static function () use ($polls) {
            $polls[] = true;
            return new PollActivityExecutionResponse();
        });

        try {
            ActivityClient::create($client)->getHandle('activity-id')->getResult(timeout: 1);
            \Testo\Assert::fail('Expected TimeoutException');
        } catch (TimeoutException) {
            \Testo\Assert::numeric($polls->count())->lessThanOrEqual(11);
        }
    }

    #[\Testo\Test]
    public function testInterceptorReturnsStartOutputWithoutCallingService(): void
    {
        $client = $this->mockClient();
        $client->expects('StartActivityExecution')->never();
        $interceptor = new class implements ActivityClientCallsInterceptor {
            use ActivityClientCallsInterceptorTrait;

            public function start(StartInput $input, callable $next): StartOutput
            {
                return new StartOutput('intercepted-id', 'intercepted-run');
            }
        };

        $handle = ActivityClient::create($client, interceptorProvider: new SimplePipelineProvider([$interceptor]))
            ->start('type', self::validOptions());

        \Testo\Assert::same($handle->getID(), 'intercepted-id');
        \Testo\Assert::same($handle->getRunID(), 'intercepted-run');
    }

    #[\Testo\Test]
    public function testNotFoundBecomesActivityNotFoundException(): void
    {
        $client = $this->mockClient();
        $client->allows('DescribeActivityExecution')->throws(new ServiceClientException((object) ['code' => StatusCode::NOT_FOUND, 'details' => 'not found', 'metadata' => []]));

        try {
            ActivityClient::create($client)->getHandle('activity-id', 'run-id')->describe();
            \Testo\Assert::fail('Expected ActivityNotFoundException');
        } catch (ActivityNotFoundException $e) {
            \Testo\Assert::same($e->activityId, 'activity-id');
            \Testo\Assert::same($e->runId, 'run-id');
        }
    }

    #[\Testo\Test]
    public function testNamespaceOverride(): void
    {
        $captured = new \ArrayObject();
        $client = $this->mockClient();
        $client->allows('RequestCancelActivityExecution')->resolves(static function (RequestCancelActivityExecutionRequest $request) use ($captured) {
            $captured['cancel'] = $request;
            return new RequestCancelActivityExecutionResponse();
        });
        $client->allows('CountActivityExecutions')->resolves(static function (CountActivityExecutionsRequest $request) use ($captured) {
            $captured['count'] = $request;
            return new CountActivityExecutionsResponse();
        });
        $activityClient = ActivityClient::create($client);

        $activityClient->getHandle('activity-id', 'run-id', 'other-namespace')->cancel();
        $activityClient->countExecutions('query', 'other-namespace');

        \Testo\Assert::same($captured['cancel']->getNamespace(), 'other-namespace');
        \Testo\Assert::same($captured['count']->getNamespace(), 'other-namespace');
    }

    private static function validOptions(): StartActivityOptions
    {
        return StartActivityOptions::new()
            ->withId('activity-id')
            ->withTaskQueue('queue')
            ->withStartToCloseTimeout(10);
    }

    private static function resultResponse(string $runId, array $values): PollActivityExecutionResponse
    {
        return (new PollActivityExecutionResponse())->setRunId($runId)->setOutcome(
            (new ActivityExecutionOutcome())->setResult(
                EncodedValues::fromValues($values, DataConverter::createDefault())->toPayloads(),
            ),
        );
    }

    private function mockClient(): ServiceClientInterface&\JMac\Testing\DoubleInterface
    {
        $client = \JMac\Testing\Double::for(ServiceClientInterface::class);
        $client->allows('withContext')->returns($client);
        $client->allows('getContext')->returns(Context::default());

        return $client;
    }

    private static function describeResponse(): DescribeActivityExecutionResponse
    {
        return (new DescribeActivityExecutionResponse())->setInfo(
            (new ActivityExecutionInfo())
                ->setActivityType(new ActivityType(['name' => 'type']))
                ->setTaskQueue('queue'),
        );
    }
}

final class RecordingInterceptor implements ActivityClientCallsInterceptor
{
    use ActivityClientCallsInterceptorTrait {
        start as private defaultStart;
        getResult as private defaultGetResult;
        describe as private defaultDescribe;
        cancel as private defaultCancel;
        terminate as private defaultTerminate;
    }

    /** @var list<string> */
    public array $calls = [];

    public function start(StartInput $input, callable $next): StartOutput
    {
        $this->calls[] = 'start';
        return $next($input->with(header: $input->header->withValue('trace', 'traced')));
    }

    public function getResult(GetResultInput $input, callable $next): ?ValuesInterface
    {
        $this->calls[] = 'getResult';
        return $next($input);
    }

    public function describe(DescribeInput $input, callable $next): ActivityExecutionDescription
    {
        $this->calls[] = 'describe';
        return $next($input);
    }

    public function cancel(CancelInput $input, callable $next): void
    {
        $this->calls[] = 'cancel';
        $next($input);
    }

    public function terminate(TerminateInput $input, callable $next): void
    {
        $this->calls[] = 'terminate';
        $next($input);
    }
}
