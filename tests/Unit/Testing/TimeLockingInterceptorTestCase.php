<?php

declare(strict_types=1);

namespace Temporal\Tests\Unit\Testing;

use Google\Protobuf\Duration;
use Google\Protobuf\GPBEmpty;
use Google\Protobuf\Timestamp;
use Grpc\UnaryCall;
use PHPUnit\Framework\TestCase;
use Temporal\Api\Common\V1\WorkflowExecution;
use Temporal\Api\History\V1\History;
use Temporal\Api\History\V1\HistoryEvent;
use Temporal\Api\History\V1\TimerCanceledEventAttributes;
use Temporal\Api\History\V1\TimerStartedEventAttributes;
use Temporal\Api\Testservice\V1\GetCurrentTimeResponse;
use Temporal\Api\Testservice\V1\SleepRequest;
use Temporal\Api\Testservice\V1\TestServiceClient;
use Temporal\Api\Update\V1\UpdateRef;
use Temporal\Api\Update\V1\WaitPolicy;
use Temporal\Api\Workflow\V1\PendingActivityInfo;
use Temporal\Api\Workflowservice\V1\DescribeWorkflowExecutionResponse;
use Temporal\Api\Workflowservice\V1\GetWorkflowExecutionHistoryResponse;
use Temporal\Api\Workflowservice\V1\PollWorkflowExecutionUpdateRequest;
use Temporal\Api\Workflowservice\V1\PollWorkflowExecutionUpdateResponse;
use Temporal\Api\Workflowservice\V1\UpdateWorkflowExecutionRequest;
use Temporal\Client\GRPC\Context;
use Temporal\Client\GRPC\ContextInterface;
use Temporal\Client\Update\LifecycleStage;
use Temporal\Exception\Client\CanceledException;
use Temporal\Exception\Client\TimeoutException;
use Temporal\Testing\TestService;
use Temporal\Testing\TimeLockingInterceptor;

final class TimeLockingInterceptorTestCase extends TestCase
{
    /** @var list<int> */
    private array $sleeps = [];

    private TimeLockingInterceptor $interceptor;

    protected function setUp(): void
    {
        parent::setUp();
        $testClient = $this->createMock(TestServiceClient::class);
        $testClient->method('GetCurrentTime')->willReturn(
            $this->unaryCall((new GetCurrentTimeResponse())->setTime(new Timestamp())),
        );
        $testClient->method('UnlockTimeSkippingWithSleep')->willReturnCallback(function (SleepRequest $request): UnaryCall {
            $this->sleeps[] = (int) $request->getDuration()->getSeconds();
            return $this->unaryCall(new GPBEmpty());
        });
        $this->interceptor = new TimeLockingInterceptor(new TestService($testClient));
    }

    public function testSkipsToNearestTimer(): void
    {
        $this->pollAfter(new TimeoutException(), [[$this->timerStarted('a', 30), $this->timerStarted('b', 20)]]);

        self::assertSame([20], $this->sleeps);
    }

    public function testIgnoresCanceledTimer(): void
    {
        $this->pollAfter(new TimeoutException(), [[
            $this->timerStarted('a', 10),
            $this->timerStarted('b', 20),
            (new HistoryEvent())->setTimerCanceledEventAttributes((new TimerCanceledEventAttributes())->setTimerId('a')),
        ]]);

        self::assertSame([20], $this->sleeps);
    }

    public function testReadsEachHistoryPage(): void
    {
        $this->pollAfter(new TimeoutException(), [[$this->timerStarted('a', 30)], [$this->timerStarted('b', 20)]]);

        self::assertSame([20], $this->sleeps);
    }

    public function testRoundsTimerUpToWholeSecond(): void
    {
        $timer = $this->timerStarted('a', 20)->setEventTime((new Timestamp())->setNanos(1));

        $this->pollAfter(new TimeoutException(), [[$timer]]);

        self::assertSame([21], $this->sleeps);
    }

    public function testPendingActivityKeepsTime(): void
    {
        $this->pollAfter(new TimeoutException(), [[$this->timerStarted('a', 20)]], [new PendingActivityInfo()]);

        self::assertSame([], $this->sleeps);
    }

    public function testCanceledPollSkipsToTimer(): void
    {
        $this->pollAfter(new CanceledException(), [[$this->timerStarted('a', 20)]]);

        self::assertSame([20], $this->sleeps);
    }

    public function testWaitEndsAtDeadline(): void
    {
        $error = new TimeoutException();

        try {
            $this->interceptor->interceptCall(
                'PollWorkflowExecutionUpdate',
                $this->pollRequest(),
                Context::default()->withDeadline(new \DateTimeImmutable()),
                static fn() => throw $error,
            );
            self::fail('The timeout must reach the caller.');
        } catch (TimeoutException $e) {
            self::assertSame($error, $e);
        }
    }

    public function testAcceptedUpdateKeepsContext(): void
    {
        $context = Context::default();
        $request = (new UpdateWorkflowExecutionRequest())
            ->setWorkflowExecution(new WorkflowExecution())
            ->setWaitPolicy((new WaitPolicy())->setLifecycleStage(LifecycleStage::StageAccepted->value));

        $received = null;
        $this->interceptor->interceptCall(
            'UpdateWorkflowExecution',
            $request,
            $context,
            static function (string $method, object $arg, ContextInterface $ctx) use (&$received): object {
                $received = $ctx;
                return new GPBEmpty();
            },
        );

        self::assertSame($context, $received);
    }

    /**
     * @param list<list<HistoryEvent>> $pages
     * @param list<PendingActivityInfo> $activities
     */
    private function pollAfter(\Throwable $error, array $pages, array $activities = []): void
    {
        $polls = [static fn() => throw $error, static fn() => new PollWorkflowExecutionUpdateResponse()];
        $this->interceptor->interceptCall(
            'PollWorkflowExecutionUpdate',
            $this->pollRequest(),
            Context::default(),
            static function (string $method) use (&$polls, &$pages, $activities): object {
                return match ($method) {
                    'PollWorkflowExecutionUpdate' => \array_shift($polls)(),
                    'DescribeWorkflowExecution' => (new DescribeWorkflowExecutionResponse())->setPendingActivities($activities),
                    'GetWorkflowExecutionHistory' => (new GetWorkflowExecutionHistoryResponse())
                        ->setHistory((new History())->setEvents(\array_shift($pages)))
                        ->setNextPageToken($pages === [] ? '' : 'next'),
                };
            },
        );
    }

    private function pollRequest(): PollWorkflowExecutionUpdateRequest
    {
        return (new PollWorkflowExecutionUpdateRequest())
            ->setUpdateRef((new UpdateRef())->setWorkflowExecution(new WorkflowExecution()))
            ->setWaitPolicy((new WaitPolicy())->setLifecycleStage(LifecycleStage::StageCompleted->value));
    }

    private function timerStarted(string $id, int $seconds): HistoryEvent
    {
        return (new HistoryEvent())
            ->setEventTime(new Timestamp())
            ->setTimerStartedEventAttributes(
                (new TimerStartedEventAttributes())
                    ->setTimerId($id)
                    ->setStartToFireTimeout((new Duration())->setSeconds($seconds)),
            );
    }

    private function unaryCall(object $response): UnaryCall
    {
        $call = $this->createMock(UnaryCall::class);
        $call->method('wait')->willReturn([$response, (object) ['code' => 0]]);

        return $call;
    }
}
