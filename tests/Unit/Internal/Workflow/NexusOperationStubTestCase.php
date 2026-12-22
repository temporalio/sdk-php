<?php

declare(strict_types=1);

namespace Temporal\Tests\Unit\Internal\Workflow;

use PHPUnit\Framework\Attributes\CoversClass;
use PHPUnit\Framework\Attributes\DataProvider;
use PHPUnit\Framework\TestCase;
use React\Promise\Deferred;
use React\Promise\PromiseInterface;
use Temporal\Exception\Failure\ApplicationFailure;
use Temporal\Exception\Failure\CanceledFailure;
use Temporal\Exception\Failure\NexusOperationFailure;
use Temporal\Interceptor\Header;
use Temporal\Interceptor\Trait\WorkflowOutboundCallsInterceptorTrait;
use Temporal\Interceptor\WorkflowOutboundCalls\ExecuteNexusOperationInput;
use Temporal\Interceptor\WorkflowOutboundCallsInterceptor;
use Temporal\Internal\Interceptor\Pipeline;
use Temporal\Internal\Marshaller\MarshallerInterface;
use Temporal\Internal\Transport\Request\ExecuteNexusOperation;
use Temporal\Internal\Workflow\NexusOperationStub;
use Temporal\Worker\Transport\Command\RequestInterface;
use Temporal\Workflow\NexusOperationOptions;

use function React\Promise\resolve;
use function React\Promise\set_rejection_handler;

#[CoversClass(NexusOperationStub::class)]
final class NexusOperationStubTestCase extends TestCase
{
    public function testStartHandshakeRejectionRejectsWithTheFailure(): void
    {
        $started = new Deferred();
        $result = new Deferred();
        $token = '';
        $handlePromise = $this->invokeHandleFromStarted($started->promise(), $result->promise(), $token);

        $failure = $this->makeFailure('start handshake failed');
        $started->reject($failure);
        $result->reject($failure);

        self::assertSame($failure, self::rejectionOf($handlePromise));
    }

    public function testStartHandshakeRejectionDoesNotLeakTheResultRejection(): void
    {
        $recorded = [];
        $previous = set_rejection_handler(static function (\Throwable $e) use (&$recorded): void {
            $recorded[] = $e;
        });

        try {
            $started = new Deferred();
            $result = new Deferred();
            $token = '';
            $handlePromise = $this->invokeHandleFromStarted($started->promise(), $result->promise(), $token);
            $handlePromise->then(null, static fn(): null => null);

            $started->reject($this->makeFailure('start handshake failed'));
            $result->reject($this->makeFailure('result never delivered'));

            unset($handlePromise, $started, $result);
            \gc_collect_cycles();

            self::assertSame([], $recorded);
        } finally {
            set_rejection_handler($previous);
        }
    }

    public static function invalidStarts(): iterable
    {
        $hint = "Call NexusOperationOptions::withEndpoint('your-endpoint') "
            . 'before passing options to newNexusServiceStub() or newUntypedNexusServiceStub().';

        yield 'no endpoint' => [
            NexusOperationOptions::new(),
            'someOp',
            'Nexus stub for this operation has no endpoint set. ' . $hint,
        ];
        yield 'no endpoint, service known' => [
            NexusOperationOptions::new()->withService('PaymentService'),
            'someOp',
            "Nexus stub for service 'PaymentService' has no endpoint set. " . $hint,
        ];
        yield 'no service' => [
            NexusOperationOptions::new()->withEndpoint('ep'),
            'someOp',
            'Nexus service is empty; call NexusOperationOptions::withService() '
            . 'or pass a #[Service]-annotated interface to newNexusServiceStub()',
        ];
        yield 'no operation name' => [
            NexusOperationOptions::new()->withEndpoint('ep')->withService('svc'),
            '',
            'Nexus operation name must be a non-empty string',
        ];
    }

    #[DataProvider('invalidStarts')]
    public function testStartRejectsInvalidTarget(NexusOperationOptions $options, string $operation, string $message): void
    {
        $stub = $this->makeStub($options);

        $this->expectException(\InvalidArgumentException::class);
        $this->expectExceptionMessage($message);

        $stub->startAsync($operation);
    }

    public function testStartRejectsMoreThanOneInput(): void
    {
        $requests = [];
        $stub = $this->makeRecordingStub(
            NexusOperationOptions::new()->withEndpoint('ep')->withService('svc'),
            $requests,
            new class implements WorkflowOutboundCallsInterceptor {
                use WorkflowOutboundCallsInterceptorTrait;
            },
        );

        try {
            $stub->startAsync('place-order', ['order-1', 100]);
            self::fail('The second input was accepted.');
        } catch (\InvalidArgumentException $e) {
            self::assertSame('A Nexus operation accepts at most one input, 2 given.', $e->getMessage());
        }

        self::assertSame([], $requests);
    }

    public static function startCalls(): iterable
    {
        yield 'start async' => ['startAsync'];
        yield 'execute async' => ['executeAsync'];
    }

    #[DataProvider('startCalls')]
    public function testCallPassesTheOperationToTheInterceptor(string $call): void
    {
        $inputs = [];
        $interceptor = new class($inputs) implements WorkflowOutboundCallsInterceptor {
            use WorkflowOutboundCallsInterceptorTrait;

            public function __construct(
                private array &$inputs,
            ) {}

            public function executeNexusOperation(ExecuteNexusOperationInput $input, callable $next): PromiseInterface
            {
                $this->inputs[] = $input;
                return $next($input);
            }
        };
        $options = NexusOperationOptions::new()->withEndpoint('ep')->withService('svc');
        $requests = [];
        $stub = $this->makeRecordingStub($options, $requests, $interceptor);

        $stub->{$call}('place-order', ['order-1'], 'string', ['x-trace' => 'abc']);

        self::assertCount(1, $inputs);
        self::assertSame('ep', $inputs[0]->endpoint);
        self::assertSame('svc', $inputs[0]->service);
        self::assertSame('place-order', $inputs[0]->operation);
        self::assertSame(['order-1'], $inputs[0]->args);
        self::assertSame($options, $inputs[0]->options);
        self::assertSame('string', $inputs[0]->returnType);
        self::assertSame(['x-trace' => 'abc'], $inputs[0]->nexusHeaders);
        self::assertCount(2, $requests);
    }

    public function testInterceptorRewriteReachesTheStartRequest(): void
    {
        $interceptor = new class implements WorkflowOutboundCallsInterceptor {
            use WorkflowOutboundCallsInterceptorTrait;

            public function executeNexusOperation(ExecuteNexusOperationInput $input, callable $next): PromiseInterface
            {
                return $next($input->with(
                    endpoint: 'rewritten-ep',
                    service: 'RewrittenService',
                    operation: 'rewritten-op',
                    args: ['rewritten-arg'],
                    nexusHeaders: ['x-trace' => 'rewritten'],
                ));
            }
        };
        $requests = [];
        $stub = $this->makeRecordingStub(
            NexusOperationOptions::new()->withEndpoint('ep')->withService('svc'),
            $requests,
            $interceptor,
        );

        $stub->startAsync('place-order', ['order-1']);

        $startRequest = $requests[0];
        self::assertInstanceOf(ExecuteNexusOperation::class, $startRequest);
        $wireOptions = $startRequest->getOptions();
        self::assertSame('rewritten-ep', $wireOptions['endpoint']);
        self::assertSame('RewrittenService', $wireOptions['service']);
        self::assertSame('rewritten-op', $wireOptions['operation']);
        self::assertSame(['x-trace' => 'rewritten'], $wireOptions['nexusHeaders']);
        self::assertSame('rewritten-arg', $startRequest->getPayloads()->getValue(0));
    }

    public function testInterceptorCanShortCircuitTheStart(): void
    {
        $interceptor = new class implements WorkflowOutboundCallsInterceptor {
            use WorkflowOutboundCallsInterceptorTrait;

            public function executeNexusOperation(ExecuteNexusOperationInput $input, callable $next): PromiseInterface
            {
                return resolve('from-interceptor');
            }
        };
        $requests = [];
        $stub = $this->makeRecordingStub(
            NexusOperationOptions::new()->withEndpoint('ep')->withService('svc'),
            $requests,
            $interceptor,
        );

        $received = null;
        $stub->startAsync('place-order')->then(static function (mixed $value) use (&$received): void {
            $received = $value;
        });

        self::assertSame('from-interceptor', $received);
        self::assertSame([], $requests);
    }

    public function testNormalizeFailureWrapsCanceledFailureWithKnownToken(): void
    {
        $deferred = new Deferred();
        $token = '';
        $normalized = $this->invokeNormalizeFailure($deferred->promise(), $token);

        $token = 'tok-async-1';
        $deferred->reject(new CanceledFailure('cancelled by caller'));

        $captured = self::rejectionOf($normalized);
        self::assertInstanceOf(NexusOperationFailure::class, $captured);
        self::assertSame('nexus operation cancelled', $captured->getOriginalMessage());
        self::assertSame('ep', $captured->getEndpoint());
        self::assertSame('svc', $captured->getService());
        self::assertSame('place-order', $captured->getOperation());
        self::assertSame('tok-async-1', $captured->getOperationToken());
        self::assertSame(0, $captured->getScheduledEventId());
        self::assertInstanceOf(CanceledFailure::class, $captured->getPrevious());
    }

    public function testNormalizeFailureWrapsGenericThrowable(): void
    {
        $deferred = new Deferred();
        $normalized = $this->invokeNormalizeFailure($deferred->promise());

        $original = new ApplicationFailure('boom', 'BoomType', false);
        $deferred->reject($original);

        $captured = self::rejectionOf($normalized);
        self::assertInstanceOf(NexusOperationFailure::class, $captured);
        self::assertSame('nexus operation completed unsuccessfully', $captured->getOriginalMessage());
        self::assertSame($original, $captured->getPrevious());
    }

    public function testNormalizeFailurePassesThroughExistingNexusOperationFailure(): void
    {
        $deferred = new Deferred();
        $normalized = $this->invokeNormalizeFailure($deferred->promise());

        $original = new NexusOperationFailure(
            message: 'handler returned error',
            scheduledEventId: 42,
            endpoint: 'wire-ep',
            service: 'wire-svc',
            operation: 'wire-op',
            operationToken: 'tok-123',
        );
        $deferred->reject($original);

        self::assertSame($original, self::rejectionOf($normalized));
    }

    public function testNormalizeFailurePassesThroughResolvedValue(): void
    {
        $deferred = new Deferred();
        $normalized = $this->invokeNormalizeFailure($deferred->promise());

        $received = null;
        $normalized->then(
            static function ($value) use (&$received): void {
                $received = $value;
            },
        );

        $deferred->resolve('payload');

        self::assertSame('payload', $received);
    }

    public function testGetOptionsReturnsTheStubOptions(): void
    {
        $options = NexusOperationOptions::new()->withEndpoint('ep')->withService('svc');
        $stub = $this->makeStub($options);

        self::assertSame($options, $stub->getOptions());
    }

    private static function rejectionOf(PromiseInterface $promise): ?\Throwable
    {
        $captured = null;
        $promise->then(
            null,
            static function (\Throwable $e) use (&$captured): void {
                $captured = $e;
            },
        );
        return $captured;
    }

    private function makeFailure(string $message): NexusOperationFailure
    {
        return new NexusOperationFailure(
            message: $message,
            scheduledEventId: 0,
            endpoint: 'ep',
            service: 'svc',
            operation: 'place-order',
            operationToken: '',
        );
    }

    private function invokeHandleFromStarted(
        PromiseInterface $startedPromise,
        PromiseInterface $resultPromise,
        string &$operationToken,
    ): PromiseInterface {
        $stub = $this->makeStub(
            NexusOperationOptions::new()->withEndpoint('ep')->withService('svc'),
        );

        $method = new \ReflectionMethod(NexusOperationStub::class, 'handleFromStarted');

        return $method->invokeArgs($stub, [$startedPromise, $resultPromise, null, &$operationToken]);
    }

    private function makeStub(NexusOperationOptions $options): NexusOperationStub
    {
        /** @var MarshallerInterface<array> $marshaller */
        $marshaller = $this->createStub(MarshallerInterface::class);
        return new NexusOperationStub(
            $marshaller,
            $options,
            Header::empty(),
            Pipeline::prepare([]),
        );
    }

    /**
     * @param list<RequestInterface> $requests
     */
    private function makeRecordingStub(
        NexusOperationOptions $options,
        array &$requests,
        WorkflowOutboundCallsInterceptor $interceptor,
    ): NexusOperationStub {
        /** @var MarshallerInterface<array> $marshaller */
        $marshaller = $this->createStub(MarshallerInterface::class);
        $marshaller->method('marshal')->willReturn([]);

        return new class($marshaller, $options, Pipeline::prepare([$interceptor]), $requests) extends NexusOperationStub {
            /**
             * @param MarshallerInterface<array> $marshaller
             * @param Pipeline<WorkflowOutboundCallsInterceptor, PromiseInterface> $pipeline
             * @param list<RequestInterface> $requests
             */
            public function __construct(
                MarshallerInterface $marshaller,
                NexusOperationOptions $options,
                Pipeline $pipeline,
                private array &$requests,
            ) {
                parent::__construct($marshaller, $options, Header::empty(), $pipeline);
            }

            protected function request(RequestInterface $request, bool $cancellable = true): PromiseInterface
            {
                $this->requests[] = $request;
                return (new Deferred())->promise();
            }
        };
    }

    private function invokeNormalizeFailure(PromiseInterface $promise, string &$operationToken = ''): PromiseInterface
    {
        $stub = $this->makeStub(
            NexusOperationOptions::new()->withEndpoint('ep')->withService('svc'),
        );

        $method = new \ReflectionMethod(NexusOperationStub::class, 'normalizeFailure');

        return $method->invokeArgs($stub, [$promise, 'ep', 'svc', 'place-order', &$operationToken]);
    }
}
