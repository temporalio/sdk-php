<?php

/**
 * This file is part of Temporal package.
 *
 * For the full copyright and license information, please view the LICENSE
 * file that was distributed with this source code.
 */

declare(strict_types=1);

namespace Temporal\Tests\Nexus\Fixtures\Service;

use Temporal\Client\WorkflowOptions;
use Temporal\Nexus\Attribute\ServiceHandler;
use Temporal\Nexus\Handler\OperationStartResult;
use Temporal\Nexus\NexusClient;

#[ServiceHandler(GreetingServiceInterface::class)]
final class ThrowingGreetingService
{
    public function __construct(
        private readonly ?\Throwable $hello1Throw = null,
    ) {}

    public function sayHello1(string $name): string
    {
        if ($this->hello1Throw !== null) {
            throw $this->hello1Throw;
        }
        return 'ok';
    }

    public function sayHello2(NexusClient $client, string $name): OperationStartResult
    {
        return $client->startWorkflow(
            FakeGreetingWorkflow::class,
            WorkflowOptions::new()->withWorkflowId('throwing-workflow'),
        );
    }
}
