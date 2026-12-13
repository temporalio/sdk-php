<?php

declare(strict_types=1);

namespace Temporal\Tests\Unit\Router;

use Psr\Log\NullLogger;
use React\Promise\Deferred;
use Spiral\Attributes\AnnotationReader;
use Spiral\Attributes\AttributeReader;
use Spiral\Attributes\Composite\SelectiveReader;
use Spiral\Attributes\ReaderInterface;
use Temporal\DataConverter\DataConverterInterface;
use Temporal\DataConverter\EncodedValues;
use Temporal\Exception\ExceptionInterceptorInterface;
use Temporal\Interceptor\Header;
use Temporal\Interceptor\SimplePipelineProvider;
use Temporal\Internal\Activity\ActivityContext;
use Temporal\Internal\Declaration\Reader\ActivityReader;
use Temporal\Internal\Marshaller\MarshallerInterface;
use Temporal\Internal\Queue\QueueInterface;
use Temporal\Internal\ServiceContainer;
use Temporal\Internal\Transport\ClientInterface;
use Temporal\Internal\Transport\Router\InvokeActivity;
use Temporal\Internal\Workflow\Logger;
use Temporal\Tests\Unit\Framework\Requests\InvokeActivity as Request;
use Temporal\Tests\Unit\AbstractUnit;
use Temporal\Worker\Environment\EnvironmentInterface;
use Temporal\Worker\LoopInterface;
use Temporal\Worker\Transport\RPCConnectionInterface;

final class InvokeActivityTestCase extends AbstractUnit
{
    private ServiceContainer $services;
    private InvokeActivity $router;
    private ActivityContext $activityContext;

    #[\Testo\Test]
    public function testFinalizerIsCalledOnSuccessActivityInvocation(): void
    {
        $finalizerWasCalled = false;
        $this->services->activities->addFinalizer(
            static function () use (&$finalizerWasCalled): void {
                $finalizerWasCalled = true;
            },
        );

        $this->activityContext->getInfo()->type->name = 'DummyActivityDoNothing';
        $request = new Request('DummyActivityDoNothing', EncodedValues::fromValues([]));
        $this->router->handle($request, [], new Deferred());
        \Testo\Assert::true($finalizerWasCalled);
    }

    #[\Testo\Test]
    public function testFinalizerIsCalledOnFailedActivityInvocation(): void
    {
        $finalizerWasCalled = false;
        $this->services->activities->addFinalizer(
            function (\Throwable $error) use (&$finalizerWasCalled): void {
                $finalizerWasCalled = true;
                \Testo\Assert::instanceOf($error, \RuntimeException::class);
                \Testo\Assert::same($error->getMessage(), 'Failed');
            },
        );

        $this->activityContext->getInfo()->type->name = 'DummyActivityDoFail';
        $request = new Request('DummyActivityDoFail', EncodedValues::fromValues([]));
        $this->router->handle($request, [], new Deferred());
        \Testo\Assert::true($finalizerWasCalled);
    }

    #[\Testo\Lifecycle\BeforeTest]
    protected function setUp(): void
    {
        $rpc = \JMac\Testing\Double::for(RPCConnectionInterface::class);

        $dataConverter = \JMac\Testing\Double::for(DataConverterInterface::class);
        $marshaller = \JMac\Testing\Double::for(MarshallerInterface::class);
        $this->activityContext = new ActivityContext(
            $rpc,
            $dataConverter,
            EncodedValues::empty(),
            Header::empty(),
        );
        $marshaller->expects('unmarshal')->times(1)->returns($this->activityContext);

        $this->services = new ServiceContainer(
            \JMac\Testing\Double::for(LoopInterface::class),
            \JMac\Testing\Double::for(EnvironmentInterface::class),
            \JMac\Testing\Double::for(ClientInterface::class),
            \JMac\Testing\Double::for(ReaderInterface::class),
            \JMac\Testing\Double::for(QueueInterface::class),
            $marshaller,
            $dataConverter,
            \JMac\Testing\Double::for(ExceptionInterceptorInterface::class),
            new SimplePipelineProvider(),
            new NullLogger(),
        );
        $activityReader = new ActivityReader(new SelectiveReader([new AnnotationReader(), new AttributeReader()]));
        foreach ($activityReader->fromClass(DummyActivity::class) as $proto) {
            $this->services->activities->add($proto);
        }

        $this->router = new InvokeActivity($this->services, $rpc, new SimplePipelineProvider());
    }
}
