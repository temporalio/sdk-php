<?php

declare(strict_types=1);

namespace App\Dto;

use Temporal\Workflow;
use Temporal\Workflow\WorkflowInterface;
use Temporal\Workflow\WorkflowMethod;

#[WorkflowInterface]
final class RouteWorkflow
{
    #[WorkflowMethod('Route')]
    public function run(Route $route)
    {
        $visited = [];
        foreach ($route->stops as $stop) {
            $visited[] = yield from $this->visit($stop);
        }

        return $visited;
    }

    private function visit(string $stop): \Generator
    {
        yield Workflow::timer(1);

        return "{$stop} is done";
    }
}
