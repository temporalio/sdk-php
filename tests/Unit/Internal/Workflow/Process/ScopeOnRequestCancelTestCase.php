<?php

declare(strict_types=1);

namespace Temporal\Tests\Unit\Internal\Workflow\Process;

use React\Promise\PromiseInterface;
use Temporal\Internal\Transport\ClientInterface;
use Temporal\Internal\Workflow\Process\Scope;
use Temporal\Internal\Workflow\ScopeContext;
use Temporal\Internal\Workflow\WorkflowContext;
use Temporal\Worker\Transport\Command\RequestInterface;

/**
 * A non-cancellable request (e.g. the CompleteWorkflow command sent by Process::complete())
 * is still allowed through ScopeContext::request() after the scope was cancelled. Its onRequest
 * handler must NOT fire on registration: firing would call client->cancel() on the just-queued
 * command and silently strip the completion, leaving the workflow unable to finish.
 */
final class ScopeOnRequestCancelTestCase
{
    #[\Testo\Test]
    public function nonCancellableRequestInCancelledScopeKeepsQueuedCommand(): void
    {
        $client = \JMac\Testing\Double::for(ClientInterface::class);
        $client->allows('isQueued')->returns(true);
        $client->expects('cancel')->never();
        $client->expects('request')->never();

        $context = \JMac\Testing\Double::for(WorkflowContext::class);
        $context->allows('getClient')->returns($client);

        $request = \JMac\Testing\Double::for(RequestInterface::class);
        $request->allows('getID')->returns(42);

        $scope = new OnRequestProbeScope($context, \JMac\Testing\Double::for(ScopeContext::class));
        $scope->cancel();

        $scope->callOnRequest($request, \JMac\Testing\Double::for(PromiseInterface::class), cancellable: false);
    }
}

final class OnRequestProbeScope extends Scope
{
    public function __construct(WorkflowContext $context, ScopeContext $scopeContext)
    {
        $this->context = $context;
        $this->scopeContext = $scopeContext;
    }

    public function callOnRequest(RequestInterface $request, PromiseInterface $promise, bool $cancellable = true): void
    {
        $this->onRequest($request, $promise, $cancellable);
    }

    protected function makeCurrent(): void
    {
        // no-op: avoid the global Workflow context facade in isolation
    }
}
