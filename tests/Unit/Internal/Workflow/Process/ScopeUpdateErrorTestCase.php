<?php

declare(strict_types=1);

namespace Temporal\Tests\Unit\Internal\Workflow\Process;

use PHPUnit\Framework\TestCase;
use Psr\Log\NullLogger;
use React\Promise\Deferred;
use Temporal\DataConverter\DataConverter;
use Temporal\DataConverter\EncodedValues;
use Temporal\DataConverter\ValuesInterface;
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
    public function testUpdateBodyErrorRejectsResultAfterStateChange(): void
    {
        $workflow = new UpdateErrorWorkflow();
        [$resolved, , $error] = $this->runUpdate($workflow, 'fail', EncodedValues::empty());

        self::assertSame(1, $workflow->state);
        self::assertFalse($resolved, 'The update completed with a null result after a handler error.');
        self::assertInstanceOf(InvalidArgumentException::class, $error);
        self::assertInstanceOf(\TypeError::class, $error->getPrevious());
        self::assertSame('strlen(): Argument #1 ($string) must be of type string, array given', $error->getMessage());
    }

    public function testUpdateDecodeErrorRejectsResultBeforeHandlerRuns(): void
    {
        $workflow = new UpdateErrorWorkflow();
        $values = $this->createMock(ValuesInterface::class);
        $values->method('count')->willReturn(1);
        $values->method('getValue')->willThrowException(new \RuntimeException('Cannot decode input.'));

        [$resolved, , $error] = $this->runUpdate($workflow, 'accept', $values);

        self::assertSame(0, $workflow->state);
        self::assertFalse($resolved, 'The update completed with a null result after a decode error.');
        self::assertInstanceOf(InvalidArgumentException::class, $error);
        self::assertSame('Cannot decode input.', $error->getMessage());
    }

    public function testUpdateReturnsHandlerResult(): void
    {
        $workflow = new UpdateErrorWorkflow();

        self::assertSame([true, 'value', null], $this->runUpdate($workflow, 'accept', EncodedValues::fromValues(['value'])));
        self::assertSame(1, $workflow->state);
    }

    private function runUpdate(UpdateErrorWorkflow $workflow, string $method, ValuesInterface $values): array
    {
        $services = ServiceContainer::fromWorkerFactory(
            new WorkerFactoryMock(DataConverter::createDefault()),
            ExceptionInterceptor::createDefault(),
            new SimplePipelineProvider(),
            new NullLogger(),
        );
        $state = new HandlerState();
        $context = $this->createMock(WorkflowContext::class);
        $context->method('getHandlerState')->willReturn($state);
        $scopeContext = $this->createMock(ScopeContext::class);
        $scopeContext->expects(self::never())->method('panic');
        $scope = new UpdateErrorScope($services, $context, $scopeContext);
        $resolver = new Deferred();
        $resolved = false;
        $result = null;
        $error = null;
        $resolver->promise()->then(
            static function (mixed $value) use (&$resolved, &$result): void {
                $resolved = true;
                $result = $value;
            },
            static function (\Throwable $value) use (&$error): void {
                $error = $value;
            },
        );
        $scope->startUpdate(
            new MethodHandler($workflow, new \ReflectionMethod($workflow, $method)),
            new UpdateInput('change', 'update-id', new WorkflowInfo(), $values, Header::empty(), false),
            $resolver,
        );

        self::assertFalse($state->hasRunningHandlers());
        return [$resolved, $result, $error];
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
    public int $state = 0;

    public function fail(): int
    {
        ++$this->state;
        return \strlen([]);
    }

    public function accept(string $value): string
    {
        ++$this->state;
        return $value;
    }
}
