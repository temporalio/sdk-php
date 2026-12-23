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
use Temporal\Exception\Failure\CanceledFailure;
use Temporal\Exception\IllegalStateException;
use Temporal\Internal\Transport\CompletableResult;
use Temporal\Internal\Workflow\Process\CallbackFiber;
use Temporal\Internal\Workflow\Process\Scope;
use Temporal\Worker\Transport\Command\RequestInterface;
use Temporal\Workflow\CancellationScopeInterface;
use Temporal\Workflow\ScopedContextInterface;
use Temporal\Workflow\UpdateContext;

class ScopeContext extends WorkflowContext implements ScopedContextInterface
{
    /** @var \Closure(RequestInterface, PromiseInterface, bool $cancellable): void */
    private \Closure $onRequest;

    private WorkflowContext $parent;
    private Scope $scope;
    private ?UpdateContext $updateContext = null;

    /**
     * Creates scope specific context.
     *
     * @param \Closure(RequestInterface, PromiseInterface, bool $cancellable): void $onRequest
     */
    public static function fromWorkflowContext(
        WorkflowContext $context,
        Scope $scope,
        \Closure $onRequest,
        ?UpdateContext $updateContext,
    ): self {
        $ctx = new self(
            $context->services,
            $context->client,
            $context->workflowInstance,
            $context->input,
            $context->getLastCompletionResultValues(),
            $context->handlers,
        );

        $ctx->parent = $context;
        $ctx->scope = $scope;
        $ctx->onRequest = $onRequest;
        $ctx->updateContext = $updateContext;
        $ctx->readonly = $context->readonly;
        /** @psalm-suppress UnsupportedPropertyReferenceUsage */
        $ctx->inReadOnlyCallback = &$context->inReadOnlyCallback;
        /** @psalm-suppress UnsupportedPropertyReferenceUsage */
        $ctx->evicted = &$context->evicted;
        $ctx->continueAsNew = $context->continueAsNew;
        $ctx->trace = &$context->trace;
        $ctx->currentDetails = &$context->currentDetails;
        $ctx->childWorkflowSequence = &$context->childWorkflowSequence;

        return $ctx;
    }

    #[\Override]
    public function assertWritable(): void
    {
        if ($this->inReadOnlyCallback) {
            throw new IllegalStateException(
                'Workflow calls that send commands are not allowed inside read-only callbacks.',
            );
        }

        $this->parent->assertWritable();
    }

    public function async(callable $handler): CancellationScopeInterface
    {
        $this->assertWritable();

        return $this->scope->startScope($handler, false);
    }

    public function asyncDetached(callable $handler): CancellationScopeInterface
    {
        $this->assertWritable();

        return $this->scope->startScope($handler, true);
    }

    #[\Override]
    public function request(
        RequestInterface $request,
        bool $cancellable = true,
        bool $waitResponse = true,
    ): PromiseInterface {
        $this->assertWritable();

        $cancellable && $this->scope->isCancelled() && throw new CanceledFailure(
            'Attempt to send request to cancelled scope',
        );

        if (!$waitResponse) {
            return $this->parent->request($request, cancellable: $cancellable, waitResponse: false);
        }

        $promise = $this->parent->request($request, cancellable: $cancellable);
        ($this->onRequest)($request, $promise, $cancellable);

        $result = new CompletableResult(
            $this,
            $this->services->loop,
            $promise,
            $this->scope->getLayer(),
        );
        $this->scope->own($result);

        return $result;
    }

    public function own(PromiseInterface $promise): void
    {
        $this->scope->own($promise);
    }

    public function deferCallback(\Closure $tick): void
    {
        $this->scope->deferCallback($tick);
    }

    public function ownCallback(CallbackFiber $callback): void
    {
        $this->scope->ownCallback($callback);
    }

    public function disownCallback(CallbackFiber $callback): void
    {
        $this->scope->disownCallback($callback);
    }

    public function getUpdateContext(): ?UpdateContext
    {
        return $this->updateContext;
    }

    public function resolveConditions(): void
    {
        $this->parent->resolveConditions();
    }

    public function resolveConditionGroup(string $conditionGroupId): void
    {
        $this->parent->resolveConditionGroup($conditionGroupId);
    }

    public function rejectConditionGroup(string $conditionGroupId): void
    {
        $this->parent->rejectConditionGroup($conditionGroupId);
    }

    #[\Override]
    public function destroy(): void
    {
        parent::destroy();
        unset($this->scope, $this->parent, $this->onRequest);
    }

    protected function addCondition(string $conditionGroupId, callable $condition): PromiseInterface
    {
        $deferred = new Deferred();
        $this->parent->awaits[$conditionGroupId][] = [$condition, $deferred];
        $this->scope->onAwait($deferred);

        $result = new CompletableResult(
            $this,
            $this->services->loop,
            $deferred->promise(),
            $this->scope->getLayer(),
        );
        $this->scope->own($result);

        return $result;
    }
}
