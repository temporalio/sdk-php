<?php

/**
 * This file is part of Temporal package.
 *
 * For the full copyright and license information, please view the LICENSE
 * file that was distributed with this source code.
 */

declare(strict_types=1);

namespace Temporal\Nexus\Handler\Internal;

use Temporal\Internal\Declaration\Reader\NexusServiceReader;
use Temporal\Nexus\Exception\ErrorType;
use Temporal\Nexus\Exception\HandlerException;
use Temporal\Nexus\Handler\OperationCancelDetails;
use Temporal\Nexus\Handler\OperationContext;
use Temporal\Nexus\Handler\OperationHandlerInterface;
use Temporal\Nexus\Handler\OperationStartDetails;
use Temporal\Nexus\Handler\OperationStartResult;
use Temporal\Nexus\NexusClient;
use Temporal\Nexus\WorkflowRunOperation;

/**
 * @internal
 * @implements OperationHandlerInterface<mixed, mixed>
 */
final class MethodOperationHandler implements OperationHandlerInterface
{
    public function __construct(
        private readonly object $instance,
        private readonly \ReflectionMethod $method,
    ) {}

    public function start(
        OperationContext $context,
        OperationStartDetails $details,
        mixed $param,
    ): OperationStartResult {
        $args = [];
        foreach ($this->method->getParameters() as $parameter) {
            $args[] = NexusServiceReader::acceptsNexusClient($parameter) ? new NexusClient($details) : $param;
        }

        $result = $this->method->invoke($this->instance, ...$args);

        return $result instanceof OperationStartResult ? $result : OperationStartResult::sync($result);
    }

    public function cancel(
        OperationContext $context,
        OperationCancelDetails $details,
    ): void {
        if (!NexusServiceReader::returnsStartResult($this->method)) {
            throw HandlerException::create(
                ErrorType::NotImplemented,
                \sprintf(
                    'Operation %s/%s is synchronous and cannot be cancelled',
                    $context->service,
                    $context->operation,
                ),
            );
        }

        WorkflowRunOperation::cancel($details->operationToken);
    }
}
