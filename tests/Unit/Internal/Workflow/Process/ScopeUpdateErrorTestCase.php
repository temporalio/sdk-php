<?php

declare(strict_types=1);

namespace Temporal\Tests\Unit\Internal\Workflow\Process;

use PHPUnit\Framework\TestCase;
use Psr\Log\NullLogger;
use React\Promise\Deferred;
use Temporal\Api\Common\V1\Payload;
use Temporal\Api\Common\V1\Payloads;
use Temporal\DataConverter\DataConverter;
use Temporal\DataConverter\EncodedValues;
use Temporal\DataConverter\ValuesInterface;
use Temporal\Exception\DataConverterException;
use Temporal\Exception\ExceptionInterceptor;
use Temporal\Exception\InvalidArgumentException;
use Temporal\Interceptor\Header;
use Temporal\Interceptor\SimplePipelineProvider;
use Temporal\Interceptor\WorkflowInbound\UpdateInput;
use Temporal\Internal\Declaration\MethodHandler;
use Temporal\Internal\ServiceContainer;
use Temporal\Internal\Workflow\Process\HandlerState;
use Temporal\Internal\Workflow\Process\Scope;
use Temporal\Internal\Workflow\ScopeContext;
use Temporal\Internal\Workflow\WorkflowContext;
use Temporal\Tests\Unit\Framework\WorkerFactoryMock;
use Temporal\Workflow\WorkflowInfo;

final class ScopeUpdateErrorTestCase extends TestCase
{
    public function testUpdateIsRejectedWhenHandlerThrowsTypeError(): void
    {
        $error = $this->runUpdate('fail', EncodedValues::empty());

        self::assertInstanceOf(InvalidArgumentException::class, $error);
        self::assertInstanceOf(\TypeError::class, $error->getPrevious());
        self::assertSame('strlen(): Argument #1 ($string) must be of type string, array given', $error->getMessage());
    }

    public function testUpdateIsRejectedWhenArgumentCannotBeDecoded(): void
    {
        $payload = new Payload(['metadata' => ['encoding' => 'json/plain'], 'data' => '{']);
        $values = EncodedValues::fromPayloads(new Payloads(['payloads' => [$payload]]), DataConverter::createDefault());

        $error = $this->runUpdate('accept', $values);

        self::assertInstanceOf(InvalidArgumentException::class, $error);
        self::assertInstanceOf(DataConverterException::class, $error->getPrevious());
        self::assertSame($error->getPrevious()->getMessage(), $error->getMessage());
    }

    private function runUpdate(string $method, ValuesInterface $values): ?\Throwable
    {
        $services = ServiceContainer::fromWorkerFactory(
            new WorkerFactoryMock(DataConverter::createDefault()),
            ExceptionInterceptor::createDefault(),
            new SimplePipelineProvider(),
            new NullLogger(),
        );
        $context = $this->createMock(WorkflowContext::class);
        $context->method('getHandlerState')->willReturn(new HandlerState());
        $scope = new UpdateErrorScope($services, $context, $this->createMock(ScopeContext::class));

        $resolver = new Deferred();
        $error = null;
        $resolver->promise()->catch(static function (\Throwable $e) use (&$error): void {
            $error = $e;
        });

        $workflow = new UpdateErrorWorkflow();
        $scope->startUpdate(
            new MethodHandler($workflow, new \ReflectionMethod($workflow, $method)),
            new UpdateInput('change', 'update-id', new WorkflowInfo(), $values, Header::empty(), false),
            $resolver,
        );

        return $error;
    }
}

final class UpdateErrorScope extends Scope
{
    public function __construct(ServiceContainer $services, WorkflowContext $context, ScopeContext $scopeContext)
    {
        parent::__construct($services);
        $this->context = $context;
        $this->scopeContext = $scopeContext;
    }

    protected function makeCurrent(): void {}
}

final class UpdateErrorWorkflow
{
    public function fail(): int
    {
        return \strlen([]);
    }

    public function accept(int $value): int
    {
        return $value;
    }
}
