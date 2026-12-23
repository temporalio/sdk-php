<?php

/**
 * This file is part of Temporal package.
 *
 * For the full copyright and license information, please view the LICENSE
 * file that was distributed with this source code.
 */

declare(strict_types=1);

namespace Temporal\Internal\Workflow;

use React\Promise\Deferred;
use React\Promise\PromiseInterface;
use Temporal\DataConverter\EncodedValues;
use Temporal\DataConverter\Type;
use Temporal\DataConverter\ValuesInterface;
use Temporal\Interceptor\Header;
use Temporal\Interceptor\HeaderInterface;
use Temporal\Interceptor\WorkflowOutboundCalls\SignalExternalWorkflowInput;
use Temporal\Interceptor\WorkflowOutboundCallsInterceptor;
use Temporal\Internal\Interceptor\Pipeline;
use Temporal\Internal\Marshaller\MarshallerInterface;
use Temporal\Internal\Transport\Request\ExecuteChildWorkflow;
use Temporal\Internal\Transport\Request\GetChildWorkflowExecution;
use Temporal\Internal\Transport\Request\SignalExternalWorkflow;
use Temporal\Internal\Promise\WorkflowPromise;
use Temporal\Internal\Workflow\Process\Awaiter;
use Temporal\Worker\FeatureFlags;
use Temporal\Worker\Transport\Command\RequestInterface;
use Temporal\Workflow;
use Temporal\Workflow\ChildWorkflowOptions;
use Temporal\Workflow\ChildWorkflowStubInterface;
use Temporal\Workflow\ParentClosePolicy;
use Temporal\Workflow\WorkflowExecution;

use function React\Promise\reject;

/**
 * @psalm-import-type TType from Type
 */
final class ChildWorkflowStub implements ChildWorkflowStubInterface
{
    private Deferred $execution;
    private ?PromiseInterface $executionPromise = null;
    private ?PromiseInterface $result = null;
    private bool $started = false;
    private bool $executionSettled = false;
    private ?\Throwable $startFailure = null;
    private HeaderInterface $header;

    /**
     * @param MarshallerInterface<array> $marshaller
     * @param Pipeline<WorkflowOutboundCallsInterceptor, PromiseInterface> $callsInterceptor
     */
    public function __construct(
        private readonly MarshallerInterface $marshaller,
        private readonly string $workflow,
        private readonly ChildWorkflowOptions $options,
        HeaderInterface|array $header,
        private readonly Pipeline $callsInterceptor,
    ) {
        $this->execution = new Deferred();
        $this->header = \is_array($header) ? Header::fromValues($header) : $header;
    }

    public function getChildWorkflowType(): string
    {
        return $this->workflow;
    }

    public function getExecution(): WorkflowExecution
    {
        Awaiter::assertManaged();

        return Awaiter::await($this->getExecutionAsync());
    }

    public function getExecutionAsync(): PromiseInterface
    {
        return $this->executionPromise ??= WorkflowPromise::of($this->execution->promise());
    }

    public function start(...$args): WorkflowExecution
    {
        Awaiter::assertManaged();

        return Awaiter::await($this->startAsync(...$args));
    }

    public function startAsync(...$args): PromiseInterface
    {
        return WorkflowPromise::of($this->startExecution(...$args));
    }

    public function getResult($returnType = null): mixed
    {
        $this->assertStarted();
        Awaiter::assertManaged();

        return Awaiter::await($this->getResultAsync($returnType));
    }

    public function getResultAsync($returnType = null): PromiseInterface
    {
        return WorkflowPromise::of($this->resultOf($returnType));
    }

    public function execute(array $args = [], $returnType = null): mixed
    {
        Awaiter::assertManaged();

        return Awaiter::await($this->executeAsync($args, $returnType));
    }

    public function executeAsync(array $args = [], $returnType = null): PromiseInterface
    {
        return WorkflowPromise::of($this->startExecution(...$args)->then(fn() => $this->resultOf($returnType)));
    }

    public function getOptions(): ChildWorkflowOptions
    {
        return $this->options;
    }

    public function signal(string $name, array $args = []): void
    {
        Awaiter::assertManaged();

        Awaiter::await($this->signalAsync($name, $args));
    }

    public function signalAsync(string $name, array $args = []): PromiseInterface
    {
        return WorkflowPromise::of($this->execution->promise()->then(
            function (WorkflowExecution $execution) use ($name, $args): PromiseInterface {
                return $this->callsInterceptor->with(
                    fn(SignalExternalWorkflowInput $input): PromiseInterface => $this->request(
                        new SignalExternalWorkflow(
                            $input->namespace,
                            $input->workflowId,
                            $input->runId,
                            $input->signal,
                            $input->input,
                            $input->childWorkflowOnly,
                            $input->header,
                        ),
                    ),
                    'signalExternalWorkflow',
                )(new SignalExternalWorkflowInput(
                    $this->resolveNamespace(),
                    $execution->getID(),
                    null,
                    $name,
                    EncodedValues::fromValues($args),
                    true,
                    Header::empty(),
                ));
            },
        ));
    }

    protected function request(RequestInterface $request, bool $cancellable = true): PromiseInterface
    {
        return Workflow::getCurrentContext()->request($request, cancellable: $cancellable);
    }

    private function startExecution(mixed ...$args): PromiseInterface
    {
        if ($this->started) {
            throw new \LogicException('Child workflow already has been executed');
        }

        $this->started = true;

        try {
            $options = $this->options->workflowId === null
                ? $this->options->withWorkflowId($this->generateChildWorkflowId())
                : $this->options;

            $request = new ExecuteChildWorkflow(
                $this->workflow,
                EncodedValues::fromValues($args),
                $this->marshaller->marshal($options),
                $this->header,
                $this->resolveNamespace(),
                $options->workflowId,
            );

            $cancellable = FeatureFlags::$cancelAbandonedChildWorkflows
                || $this->options->parentClosePolicy !== ParentClosePolicy::Abandon->value;

            $this->result = $this->request($request, cancellable: $cancellable);

            $started = $this->request(new GetChildWorkflowExecution($request))
                ->then(
                    function (ValuesInterface $values): mixed {
                        try {
                            $execution = $values->getValue(0, WorkflowExecution::class);
                            $this->resolveExecution($execution);
                        } catch (\Throwable $error) {
                            $this->failStart($error);
                            throw $error;
                        }

                        return $execution;
                    },
                    function (\Throwable $error): never {
                        $this->failStart($error);
                        throw $error;
                    },
                );
        } catch (\Throwable $error) {
            $this->failStart($error);
            throw $error;
        }

        return EncodedValues::decodePromise($started);
    }

    private function resultOf(mixed $returnType): PromiseInterface
    {
        $this->assertStarted();

        if ($this->startFailure !== null) {
            return reject($this->startFailure);
        }

        \assert($this->result instanceof PromiseInterface);

        return EncodedValues::decodePromise($this->result, $returnType);
    }

    private function generateChildWorkflowId(): string
    {
        $context = Workflow::getCurrentContext();
        \assert($context instanceof WorkflowContext);

        return $context->generateChildWorkflowId();
    }

    private function resolveNamespace(): string
    {
        return $this->options->namespace !== ''
            ? $this->options->namespace
            : Workflow::getCurrentContext()->getInfo()->namespace;
    }

    private function assertStarted(): void
    {
        if (!$this->started) {
            throw new \TypeError('Child workflow has not been started');
        }
    }

    private function resolveExecution(WorkflowExecution $execution): void
    {
        if ($this->executionSettled) {
            return;
        }

        $this->executionSettled = true;
        $this->execution->resolve($execution);
    }

    private function failStart(\Throwable $error): void
    {
        $this->startFailure ??= $error;

        if ($this->executionSettled) {
            return;
        }

        $this->executionSettled = true;
        Awaiter::enterSettle();
        try {
            $this->execution->reject($error);
        } finally {
            Awaiter::leave();
        }
    }
}
