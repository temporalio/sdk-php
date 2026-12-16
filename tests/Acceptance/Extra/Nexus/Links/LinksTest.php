<?php

declare(strict_types=1);

namespace Temporal\Tests\Acceptance\Extra\Nexus\Links;

use Temporal\Nexus\Attribute\Operation;
use Temporal\Nexus\Attribute\Service;
use Temporal\Nexus\Attribute\ServiceHandler;
use Temporal\Nexus\Link;
use Temporal\Nexus\Nexus;
use PHPUnit\Framework\Attributes\Test;
use Temporal\Client\WorkflowStubInterface;
use Temporal\Tests\Acceptance\App\Attribute\Stub;
use Temporal\Tests\Acceptance\App\Attribute\Worker;
use Temporal\Tests\Acceptance\App\Runtime\State;
use Temporal\Tests\Acceptance\App\TestCase;
use Temporal\Tests\Acceptance\Extra\Nexus\NexusEndpoints;
use Temporal\Tests\Acceptance\Extra\Nexus\NexusHttpClient;
use Temporal\Tests\Acceptance\Extra\Nexus\NexusWorkerOptions;
use Temporal\Workflow\WorkflowInterface;
use Temporal\Workflow\WorkflowMethod;

#[Worker(options: [NexusWorkerOptions::class, 'default'])]
class LinksTest extends TestCase
{
    #[Test]
    public function handlerLinksAppearInNexusLinkResponseHeader(
        State $state,
        NexusEndpoints $endpoints,
        NexusHttpClient $http,
        #[Stub('Extra_Nexus_Links_Bootstrap')]
        WorkflowStubInterface $stub,
    ): void {
        $stub->getResult('string');
        $endpoint = $endpoints->register($state->namespace, __NAMESPACE__, 'nexus-links');

        [$code, $body, $headers] = $http->post($endpoint, 'LinkService', 'attachTwoLinks', 'order-42');

        self::assertSame(200, $code, "Body: {$body}");
        self::assertSame(
            'count=2;links=[https://example.test/primary/primary-order-42|example.primary;'
            . 'https://example.test/audit/audit-order-42|example.audit]',
            \json_decode($body, true),
        );
        self::assertSame(
            [
                '<https://example.test/primary/primary-order-42>; type="example.primary"',
                '<https://example.test/audit/audit-order-42>; type="example.audit"',
            ],
            $headers['nexus-link'] ?? [],
        );
    }

    #[Test]
    public function malformedCallerNexusLinkReturns400(
        State $state,
        NexusEndpoints $endpoints,
        NexusHttpClient $http,
        #[Stub('Extra_Nexus_Links_Bootstrap')]
        WorkflowStubInterface $stub,
    ): void {
        $stub->getResult('string');
        $endpoint = $endpoints->register($state->namespace, __NAMESPACE__, 'nexus-links-bad');

        [$code, $body] = $http->post(
            $endpoint,
            'LinkService',
            'attachTwoLinks',
            'x',
            ['Nexus-Link' => '<https://caller.test/orphan>'],
        );

        self::assertSame(400, $code, "Body: {$body}");
    }
}

#[Service(name: 'LinkService')]
interface LinkService
{
    #[Operation]
    public function attachTwoLinks(string $suffix): string;
}

#[ServiceHandler(LinkService::class)]
class LinkServiceHandler
{
    public function attachTwoLinks(string $suffix): string
    {
        $context = Nexus::getCurrentOperationContext();
        $context->links->add(
            new Link("https://example.test/primary/primary-{$suffix}", 'example.primary'),
            new Link("https://example.test/audit/audit-{$suffix}", 'example.audit'),
        );

        $parts = [];
        foreach ($context->links->all() as $link) {
            $parts[] = "{$link->uri}|{$link->type}";
        }
        return \sprintf('count=%d;links=[%s]', \count($parts), \implode(';', $parts));
    }
}

#[WorkflowInterface]
class LinksBootstrapWorkflow
{
    #[WorkflowMethod(name: 'Extra_Nexus_Links_Bootstrap')]
    public function run(): string
    {
        return 'ready';
    }
}
