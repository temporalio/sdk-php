<?php

/**
 * This file is part of Temporal package.
 *
 * For the full copyright and license information, please view the LICENSE
 * file that was distributed with this source code.
 */

declare(strict_types=1);

namespace Temporal\Nexus;

use Temporal\Client\WorkflowClientInterface;
use Temporal\Internal\Nexus\NexusContext;
use Temporal\Internal\Support\Facade;
use Temporal\Nexus\Handler\OperationCancelDetails;
use Temporal\Nexus\Handler\OperationContext;
use Temporal\Nexus\Handler\OperationStartDetails;

/**
 * Static accessors for the active Nexus dispatch state. Use these inside operation method bodies instead of threading the context through parameters.
 */
final class Nexus extends Facade
{
    /**
     * Guard accessor for the active {@see NexusContext} of the current dispatch.
     *
     * @internal
     * @throws \LogicException when called outside a Nexus operation dispatch.
     */
    public static function getCurrentContext(): NexusContext
    {
        $context = parent::getCurrentContext();
        if (!$context instanceof NexusContext) {
            throw new \LogicException('The Nexus facade can be used only inside a Nexus operation handler.');
        }

        return $context;
    }

    /**
     * Handler-side {@see OperationContext} for the current dispatch (links, headers,
     * deadline, service definition).
     *
     * @throws \LogicException when called outside a Nexus operation dispatch.
     */
    public static function getCurrentOperationContext(): OperationContext
    {
        return self::getCurrentContext()->getCurrentOperationContext();
    }

    /**
     * Namespace, task queue and endpoint of the current operation.
     *
     * @throws \LogicException when called outside a Nexus operation dispatch.
     */
    public static function getInfo(): NexusOperationInfo
    {
        return self::getCurrentContext()->getInfo();
    }

    /**
     * Per-start details (requestId, callbackUrl, callbackHeaders, caller links).
     *
     * @throws \LogicException when called outside a start-operation dispatch.
     */
    public static function getStartDetails(): OperationStartDetails
    {
        return self::getCurrentContext()->getStartDetails();
    }

    /**
     * @throws \LogicException when called outside a cancel-operation dispatch.
     */
    public static function getCancelDetails(): OperationCancelDetails
    {
        return self::getCurrentContext()->getCancelDetails();
    }

    /**
     * @internal Plumbing for {@see \Temporal\Nexus\NexusClient} and {@see \Temporal\Nexus\WorkflowRunOperation};
     *           user code should drive backing workflows through {@see \Temporal\Nexus\NexusClient}.
     * @throws \LogicException when no WorkflowClient is available.
     */
    public static function getWorkflowClient(): WorkflowClientInterface
    {
        return self::getCurrentContext()->getWorkflowClient();
    }
}
