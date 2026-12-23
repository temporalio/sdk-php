<?php

declare(strict_types=1);

namespace App\Run;

use Temporal\Workflow\WorkflowInterface;
use Temporal\Workflow\WorkflowMethod;

final class Link
{
    public int $value = 7;
    public ?self $next = null;
}

#[WorkflowInterface]
final class GraphWorkflow
{
    private Link $first;
    private Link $alias;

    #[WorkflowMethod]
    public function run(): void
    {
        $this->first = new Link();
        $this->alias = $this->first;
        $last = $this->first;
        for ($i = 1; $i < 6; ++$i) {
            $last->next = new Link();
            $last = $last->next;
        }
        $last->next = $this->first;
    }
}
