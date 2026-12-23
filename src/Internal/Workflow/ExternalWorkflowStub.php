<?php

/**
 * This file is part of Temporal package.
 *
 * For the full copyright and license information, please view the LICENSE
 * file that was distributed with this source code.
 */

declare(strict_types=1);

namespace Temporal\Internal\Workflow;

use React\Promise\PromiseInterface;
use Temporal\DataConverter\EncodedValues;
use Temporal\Interceptor\Header;
use Temporal\Interceptor\WorkflowOutboundCalls\CancelExternalWorkflowInput;
use Temporal\Interceptor\WorkflowOutboundCalls\SignalExternalWorkflowInput;
use Temporal\Interceptor\WorkflowOutboundCallsInterceptor;
use Temporal\Internal\Interceptor\Pipeline;
use Temporal\Internal\Transport\Request\CancelExternalWorkflow;
use Temporal\Internal\Transport\Request\SignalExternalWorkflow;
use Temporal\Internal\Promise\WorkflowPromise;
use Temporal\Internal\Workflow\Process\Awaiter;
use Temporal\Worker\Transport\Command\RequestInterface;
use Temporal\Workflow;
use Temporal\Workflow\ExternalWorkflowStubInterface;
use Temporal\Workflow\WorkflowExecution;

final class ExternalWorkflowStub implements ExternalWorkflowStubInterface
{
    /**
     * @param Pipeline<WorkflowOutboundCallsInterceptor, PromiseInterface> $callsInterceptor
     */
    public function __construct(
        private WorkflowExecution $execution,
        private Pipeline $callsInterceptor,
    ) {}

    public function getExecution(): WorkflowExecution
    {
        return $this->execution;
    }

    public function signal(string $name, array $args = []): void
    {
        Awaiter::assertManaged();

        Awaiter::await($this->signalAsync($name, $args));
    }

    public function signalAsync(string $name, array $args = []): PromiseInterface
    {
        return WorkflowPromise::of($this->callsInterceptor->with(
            function (SignalExternalWorkflowInput $input): PromiseInterface {
                return $this->request(
                    new SignalExternalWorkflow(
                        $input->namespace,
                        $input->workflowId,
                        $input->runId,
                        $input->signal,
                        $input->input,
                        $input->childWorkflowOnly,
                        $input->header,
                    ),
                );
            },
            /** @see WorkflowOutboundCallsInterceptor::signalExternalWorkflow() */
            'signalExternalWorkflow',
        )(new SignalExternalWorkflowInput(
            '',
            $this->execution->getID(),
            $this->execution->getRunID(),
            $name,
            EncodedValues::fromValues($args),
            false,
            Header::empty(),
        )));
    }

    public function cancel(?string $reason = null): void
    {
        Awaiter::assertManaged();

        Awaiter::await($this->cancelAsync($reason));
    }

    public function cancelAsync(?string $reason = null): PromiseInterface
    {
        return WorkflowPromise::of($this->callsInterceptor->with(
            fn(CancelExternalWorkflowInput $input): PromiseInterface => $this
                ->request(new CancelExternalWorkflow(
                    $input->namespace,
                    $input->workflowId,
                    $input->runId,
                    $input->reason,
                )),
            /** @see WorkflowOutboundCallsInterceptor::cancelExternalWorkflow() */
            'cancelExternalWorkflow',
        )(new CancelExternalWorkflowInput(
            '',
            $this->execution->getID(),
            $this->execution->getRunID(),
            $reason,
        )));
    }

    private function request(RequestInterface $request): PromiseInterface
    {
        // todo intercept
        $context = Workflow::getCurrentContext();

        return $context->request($request);
    }
}
