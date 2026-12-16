<?php

/**
 * This file is part of Temporal package.
 *
 * For the full copyright and license information, please view the LICENSE
 * file that was distributed with this source code.
 */

declare(strict_types=1);

namespace Temporal\Internal\Nexus;

use Temporal\Client\WorkflowClientInterface;
use Temporal\Interceptor\NexusOperationOutbound\GetInfoInput;
use Temporal\Interceptor\NexusOperationOutboundCallsInterceptor;
use Temporal\Internal\Interceptor\Pipeline;
use Temporal\Nexus\Handler\OperationCancelDetails;
use Temporal\Nexus\Handler\OperationContext;
use Temporal\Nexus\Handler\OperationStartDetails;
use Temporal\Nexus\NexusOperationInfo;

/**
 * {@see $startDetails} and {@see $cancelDetails} are mutually exclusive.
 */
final class NexusContext
{
    /**
     * @param null|Pipeline<NexusOperationOutboundCallsInterceptor, mixed> $outboundPipeline
     */
    public function __construct(
        private readonly OperationContext $current,
        private readonly ?NexusOperationInfo $operation = null,
        private readonly ?WorkflowClientInterface $workflowClient = null,
        private readonly ?OperationStartDetails $startDetails = null,
        private readonly ?OperationCancelDetails $cancelDetails = null,
        private readonly ?Pipeline $outboundPipeline = null,
    ) {}

    public function getCurrentOperationContext(): OperationContext
    {
        return $this->current;
    }

    public function getInfo(): NexusOperationInfo
    {
        $info = $this->operation ?? throw new \LogicException(
            'Temporal operation context is not available for this dispatch.',
        );

        if ($this->outboundPipeline === null) {
            return $info;
        }

        return $this->outboundPipeline->with(
            /** @psalm-suppress UnusedClosureParam */
            static fn(GetInfoInput $input): NexusOperationInfo => $info,
            /** @see NexusOperationOutboundCallsInterceptor::getInfo() */
            'getInfo',
        )(new GetInfoInput());
    }

    public function getStartDetails(): OperationStartDetails
    {
        return $this->startDetails ?? throw new \LogicException(
            'Nexus::getStartDetails() called outside a start-operation dispatch.',
        );
    }

    public function getCancelDetails(): OperationCancelDetails
    {
        return $this->cancelDetails ?? throw new \LogicException(
            'Nexus::getCancelDetails() called outside a cancel-operation dispatch.',
        );
    }

    public function getWorkflowClient(): WorkflowClientInterface
    {
        return $this->workflowClient ?? throw new \LogicException(
            'Nexus::getWorkflowClient() requires a WorkflowClient. Pass it to the worker factory: WorkerFactory::create(client: $workflowClient).',
        );
    }
}
