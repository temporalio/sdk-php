<?php

declare(strict_types=1);

namespace Temporal\Worker;

use Temporal\Workflow;

/**
 * Feature flags help to smoothly introduce behavior changes that may affect existing workflows.
 * Also, there may be experimental features that are in the testing phase.
 *
 * The flags should be set before the SDK classes are initialized.
 */
final class FeatureFlags
{
    /**
     * Workflow handler must be called after all signals of the same tick are processed.
     * Set to TRUE to enable this behavior.
     *
     * @experimental
     * @since SDK 2.11.0
     * @link https://github.com/temporalio/sdk-php/issues/457
     */
    public static bool $workflowDeferredHandlerStart = false;

    /**
     * Warn about running Signal and Update handlers on Workflow finish.
     * It uses {@see Workflow::getLogger()} to output a warning message.
     *
     * @since SDK 2.11.0
     */
    public static bool $warnOnWorkflowUnfinishedHandlers = true;

    /**
     * When a parent workflow is canceled, it will also cancel all its Child Workflows, including abandoned ones.
     * This behavior is not correct and will be improved by default in the next major SDK version.
     *
     * To fix the behavior now, set this flag to TRUE. In this case, be aware of the following:
     * - If you start an abandoned Child Workflow in the main Workflow scope, it may miss
     *   the cancellation signal if you await only on the Child Workflow.
     * - If you start an abandoned Child Workflow in an async scope {@see Workflow::async()},
     *   that is later canceled, the Child Workflow will not be affected.
     * - You still can cancel abandoned Child Workflows manually by calling {@see WorkflowStubInterface::cancel()}.
     *
     * @see Workflow\ParentClosePolicy::Abandon
     *
     * @since SDK 2.16.0
     */
    public static bool $cancelAbandonedChildWorkflows = true;

    /**
     * @deprecated
     * @since SDK 2.16.0
     */
    public static bool $throwDestructMemorizedInstanceException = true;

    /**
     * Trigger deprecation warning when activity methods are used without explicit #[ActivityMethod] attribute.
     *
     * @see ActivityMethod
     * @since SDK 2.17.0
     */
    public static bool $warnOnActivityMethodWithoutAttribute = true;

    /**
     * Make scope cancellation sticky: a nested scope, an await or an onCancel handler registered
     * after the surrounding scope was already cancelled is notified immediately instead of being
     * missed. Set to TRUE to enable this behavior.
     *
     * When FALSE (default), the previous behavior is kept: cancel handlers registered after the
     * cancellation are never invoked.
     *
     * @experimental
     * @since SDK 2.18.0
     * @link https://github.com/temporalio/sdk-php/issues/769
     */
    public static bool $propagateCancellationToNewScopes = false;

    /**
     * Unblock multi-condition {@see Workflow::await()} / {@see Workflow::awaitWithTimeout()} on the
     * first settled condition, propagating a rejected promise instead of ignoring it until the
     * timeout. FALSE (default) keeps the old behavior so existing histories stay replay-compatible.
     *
     * @experimental
     * @since SDK 2.19.0
     * @link https://github.com/temporalio/sdk-php/issues/399
     */
    public static bool $settleAwaitOnFirstSettledCondition = false;

    /**
     * Reject a call that sends a command from a callback that only observes the workflow: a query
     * handler, an update validator, an await condition or a {@see Workflow::sideEffect()} callback.
     * Such a command does not belong to the workflow's own sequence and breaks replay.
     *
     * Set to FALSE to keep the previous behavior, where the command is created.
     *
     * @since SDK 2.20.0
     */
    public static bool $readOnlyWorkflowCallbacks = true;

    /**
     * @experimental
     * @since SDK 2.23.0
     */
    public static bool $cancelDetachedScopesExplicitly = false;

    /**
     * @experimental
     * @since SDK 2.23.0
     */
    public static bool $isolateScopeContexts = false;

    /**
     * @experimental
     * @since SDK 2.23.0
     */
    public static bool $keepHandlerBodyErrors = false;

    /**
     * Run the callbacks of the promises that the SDK returns in their own Fibers. Then a callback
     * can call a workflow API that waits, for example {@see Workflow::await()} or an activity method.
     *
     * Set it to FALSE only for code that calls cancel() on a promise of the library that adopted a promise
     * of the SDK. With FALSE, the SDK returns the promises of the library, and a callback that calls
     * a workflow API that waits fails the workflow task with a message that names this flag.
     *
     * @experimental
     * @since SDK 2.23.0
     */
    public static bool $allowBlockingPromiseCallbacks = true;
}
