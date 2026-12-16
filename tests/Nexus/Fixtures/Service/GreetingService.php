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
use Temporal\Nexus\Link;
use Temporal\Nexus\Nexus;
use Temporal\Nexus\NexusClient;

#[ServiceHandler(GreetingServiceInterface::class)]
final class GreetingService
{
    public const WORKFLOW_ID = 'greeting-workflow';

    /** @var callable(string): string */
    private $apiClient;

    public function __construct(callable $apiClient)
    {
        $this->apiClient = $apiClient;
    }

    public function sayHello1(string $name): string
    {
        return "Hello, {$name}!";
    }

    public function sayHello2(NexusClient $client, string $name): OperationStartResult
    {
        $details = Nexus::getStartDetails();
        if ($details->callbackUrl !== null) {
            throw new \InvalidArgumentException('This service does not support callbacks');
        }

        ($this->apiClient)($name);

        if (\str_ends_with($name, 'link')) {
            Nexus::getCurrentOperationContext()->links->add(
                new Link('http://somepath?k=v', 'com.example.MyResource'),
            );
        }

        return $client->startWorkflow(
            FakeGreetingWorkflow::class,
            WorkflowOptions::new()->withWorkflowId(self::WORKFLOW_ID),
        );
    }

}
