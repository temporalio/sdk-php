<?php

declare(strict_types=1);

namespace Temporal\Tests\Acceptance\Extra\Stability\SettledRequestsMemory;

use PHPUnit\Framework\Attributes\Test;
use Temporal\Client\WorkflowStubInterface;
use Temporal\Tests\Acceptance\App\Attribute\Stub;
use Temporal\Tests\Acceptance\App\TestCase;
use Temporal\Workflow;
use Temporal\Workflow\WorkflowMethod;

class SettledRequestsMemoryTest extends TestCase
{
    private const MAX_GROWTH_BYTES = 32 * 1024;

    #[Test]
    public function settledRequestsDoNotGrowWorkerMemory(
        #[Stub('Extra_Stability_SettledRequestsMemory')] WorkflowStubInterface $stub,
    ): void {
        self::assertLessThan(self::MAX_GROWTH_BYTES, $stub->getResult('int'));
    }
}

#[Workflow\WorkflowInterface]
class TestWorkflow
{
    private const WARM_UP_REQUESTS = 1000;
    private const MEASURED_REQUESTS = 4000;

    #[WorkflowMethod('Extra_Stability_SettledRequestsMemory')]
    public function handle(): int
    {
        $this->settleRequests(self::WARM_UP_REQUESTS);
        $before = $this->usedMemory();

        $this->settleRequests(self::MEASURED_REQUESTS);

        return $this->usedMemory() - $before;
    }

    private function settleRequests(int $count): void
    {
        for ($i = 0; $i < $count; $i++) {
            Workflow::sideEffect(static fn(): int => 1);
        }
    }

    private function usedMemory(): int
    {
        \gc_collect_cycles();

        return \memory_get_usage();
    }
}
