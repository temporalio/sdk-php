<?php

declare(strict_types=1);

namespace Temporal\Tests\Acceptance\Extra\Interceptors\SignalHeader;

use PHPUnit\Framework\Attributes\Test;
use React\Promise\PromiseInterface;
use Temporal\Activity;
use Temporal\Api\Workflowservice\V1\SignalWorkflowExecutionRequest;
use Temporal\Client\GRPC\ServiceClientInterface;
use Temporal\Client\WorkflowClientInterface;
use Temporal\Client\WorkflowOptions;
use Temporal\Client\WorkflowStubInterface;
use Temporal\DataConverter\DataConverter;
use Temporal\DataConverter\EncodedValues;
use Temporal\DataConverter\ValuesInterface;
use Temporal\Interceptor\ActivityInbound\ActivityInput;
use Temporal\Interceptor\Header;
use Temporal\Interceptor\PipelineProvider;
use Temporal\Interceptor\SimplePipelineProvider;
use Temporal\Interceptor\Trait\ActivityInboundInterceptorTrait;
use Temporal\Interceptor\Trait\WorkflowClientCallsInterceptorTrait;
use Temporal\Interceptor\Trait\WorkflowInboundCallsInterceptorTrait;
use Temporal\Interceptor\Trait\WorkflowOutboundCallsInterceptorTrait;
use Temporal\Interceptor\WorkflowClient\SignalInput as ClientSignalInput;
use Temporal\Interceptor\WorkflowClient\StartInput;
use Temporal\Interceptor\WorkflowClientCallsInterceptor;
use Temporal\Interceptor\WorkflowInbound\SignalInput;
use Temporal\Interceptor\WorkflowInboundCallsInterceptor;
use Temporal\Interceptor\WorkflowOutboundCalls\SignalExternalWorkflowInput;
use Temporal\Interceptor\WorkflowOutboundCallsInterceptor;
use Temporal\Tests\Acceptance\App\Attribute\Client;
use Temporal\Tests\Acceptance\App\Attribute\Stub;
use Temporal\Tests\Acceptance\App\Attribute\Worker;
use Temporal\Tests\Acceptance\App\Runtime\Feature;
use Temporal\Tests\Acceptance\App\Runtime\State;
use Temporal\Tests\Acceptance\App\TestCase;
use Temporal\Workflow;
use Temporal\Workflow\WorkflowExecution;
use Temporal\Workflow\WorkflowInterface;
use Temporal\Workflow\WorkflowMethod;

#[Worker(pipelineProvider: [WorkerServices::class, 'interceptors'])]
class SignalHeaderTest extends TestCase
{
    #[Test]
    public function named(
        #[Stub('Extra_Interceptors_SignalHeader', args: [false, false])] WorkflowStubInterface $stub,
        ServiceClientInterface $serviceClient,
        State $runtime,
    ): void {
        $this->signalWithHeader($stub, $serviceClient, $runtime);

        $this->assertHeaders($stub, 'signal');
    }

    #[Test]
    public function bufferedNamed(
        #[Stub('Extra_Interceptors_SignalHeader', args: [true, false])] WorkflowStubInterface $stub,
        ServiceClientInterface $serviceClient,
        State $runtime,
    ): void {
        $this->signalWithHeader($stub, $serviceClient, $runtime);
        $stub->signal('register');

        $this->assertHeaders($stub, 'signal');
    }

    #[Test]
    public function dynamic(
        #[Stub('Extra_Interceptors_SignalHeader', args: [false, true])] WorkflowStubInterface $stub,
        ServiceClientInterface $serviceClient,
        State $runtime,
    ): void {
        $this->signalWithHeader($stub, $serviceClient, $runtime);

        $this->assertHeaders($stub, 'signal');
    }

    #[Test]
    public function bufferedDynamic(
        #[Stub('Extra_Interceptors_SignalHeader', args: [true, true])] WorkflowStubInterface $stub,
        ServiceClientInterface $serviceClient,
        State $runtime,
    ): void {
        $this->signalWithHeader($stub, $serviceClient, $runtime);
        $stub->signal('register');

        $this->assertHeaders($stub, 'signal');
    }

    #[Test]
    public function client(
        #[Stub('Extra_Interceptors_SignalHeader', args: [false, false])]
        #[Client(pipelineProvider: [ClientServices::class, 'interceptors'])]
        WorkflowStubInterface $stub,
    ): void {
        $stub->signal('trace');

        $this->assertHeaders($stub, 'client');
    }

    #[Test]
    public function external(
        #[Stub('Extra_Interceptors_SignalHeader', args: [false, false])] WorkflowStubInterface $stub,
        WorkflowClientInterface $client,
        Feature $feature,
    ): void {
        $client->start(
            $client->newUntypedWorkflowStub(
                'Extra_Interceptors_SignalHeader_Sender',
                WorkflowOptions::new()->withTaskQueue($feature->taskQueue),
            ),
            $stub->getExecution()->getID(),
        );

        $this->assertHeaders($stub, 'external');
    }

    #[Test]
    public function child(
        #[Stub('Extra_Interceptors_SignalHeader_Parent')] WorkflowStubInterface $stub,
    ): void {
        $this->assertHeaders($stub, 'child');
    }

    private function signalWithHeader(
        WorkflowStubInterface $stub,
        ServiceClientInterface $serviceClient,
        State $runtime,
    ): void {
        $serviceClient->SignalWorkflowExecution(
            (new SignalWorkflowExecutionRequest())
                ->setNamespace($runtime->namespace)
                ->setWorkflowExecution($stub->getExecution()->toProtoWorkflowExecution())
                ->setSignalName('trace')
                ->setHeader(Header::fromValues(['trace' => 'signal'], DataConverter::createDefault())->toHeader()),
        );
    }

    private function assertHeaders(WorkflowStubInterface $stub, string $expected): void
    {
        $result = $stub->getResult('array', timeout: 10);

        self::assertSame($expected, $result['interceptor']);
        self::assertSame($expected, $result['workflow']);
        self::assertSame($expected, $result['activity']);
    }
}

class WorkerServices
{
    public static function interceptors(): PipelineProvider
    {
        return new SimplePipelineProvider([
            new WorkflowInboundInterceptor(),
            new WorkflowOutboundInterceptor(),
            new ActivityInboundInterceptor(),
        ]);
    }
}

class ClientServices
{
    public static function interceptors(): PipelineProvider
    {
        return new SimplePipelineProvider([new ClientInterceptor()]);
    }
}

#[WorkflowInterface]
class TestWorkflow
{
    private ?array $result = null;

    #[WorkflowMethod(name: 'Extra_Interceptors_SignalHeader')]
    public function handle(bool $buffered, bool $dynamic): \Generator
    {
        if ($buffered) {
            Workflow::registerSignal('register', fn() => $this->register($dynamic));
        } else {
            $this->register($dynamic);
        }

        yield Workflow::await(fn(): bool => $this->result !== null);

        return $this->result;
    }

    private function register(bool $dynamic): void
    {
        if ($dynamic) {
            Workflow::registerDynamicSignal(fn(string $name, ValuesInterface $arguments) => $this->trace(
                $arguments->getValue(0),
            ));
            return;
        }

        Workflow::registerSignal('trace', $this->trace(...));
    }

    private function trace(?string $interceptorHeader): \Generator
    {
        $workflowHeader = Workflow::getCurrentContext()->getHeader()->getValue('trace');
        $activityHeader = yield Workflow::executeActivity(
            'Extra_Interceptors_SignalHeader.header',
            [],
            Activity\ActivityOptions::new()->withScheduleToCloseTimeout('10 seconds'),
        );
        $this->result = [
            'interceptor' => $interceptorHeader,
            'workflow' => $workflowHeader,
            'activity' => $activityHeader,
        ];
    }
}

#[WorkflowInterface]
class SenderWorkflow
{
    #[WorkflowMethod(name: 'Extra_Interceptors_SignalHeader_Sender')]
    public function handle(string $workflowId): \Generator
    {
        yield Workflow::newUntypedExternalWorkflowStub(new WorkflowExecution($workflowId))->signal('trace');
    }
}

#[WorkflowInterface]
class ParentWorkflow
{
    #[WorkflowMethod(name: 'Extra_Interceptors_SignalHeader_Parent')]
    public function handle(): \Generator
    {
        $child = Workflow::newUntypedChildWorkflowStub('Extra_Interceptors_SignalHeader');
        yield $child->start(false, false);
        yield $child->signal('trace');

        return yield $child->getResult('array');
    }
}

#[Activity\ActivityInterface(prefix: 'Extra_Interceptors_SignalHeader.')]
class TestActivity
{
    #[Activity\ActivityMethod]
    public function header(?string $header): ?string
    {
        return $header;
    }
}

final class WorkflowInboundInterceptor implements WorkflowInboundCallsInterceptor
{
    use WorkflowInboundCallsInterceptorTrait;

    public function handleSignal(SignalInput $input, callable $next): void
    {
        if ($input->signalName === 'trace') {
            $input = $input->with(arguments: EncodedValues::fromValues([$input->header->getValue('trace')]));
        }

        $next($input);
    }
}

final class ActivityInboundInterceptor implements \Temporal\Interceptor\ActivityInboundInterceptor
{
    use ActivityInboundInterceptorTrait;

    public function handleActivityInbound(ActivityInput $input, callable $next): mixed
    {
        return $next($input->with(arguments: EncodedValues::fromValues([$input->header->getValue('trace')])));
    }
}

final class WorkflowOutboundInterceptor implements WorkflowOutboundCallsInterceptor
{
    use WorkflowOutboundCallsInterceptorTrait;

    public function signalExternalWorkflow(SignalExternalWorkflowInput $input, callable $next): PromiseInterface
    {
        $value = $input->childWorkflowOnly ? 'child' : 'external';

        return $next($input->with(header: $input->header->withValue('trace', $value)));
    }
}

final class ClientInterceptor implements WorkflowClientCallsInterceptor
{
    use WorkflowClientCallsInterceptorTrait;

    public function start(StartInput $input, callable $next): WorkflowExecution
    {
        return $next($input->with(header: $input->header->withValue('trace', 'start')));
    }

    public function signal(ClientSignalInput $input, callable $next): void
    {
        $next($input->with(header: $input->header->withValue('trace', 'client')));
    }
}
