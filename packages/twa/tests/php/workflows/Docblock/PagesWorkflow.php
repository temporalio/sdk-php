<?php

declare(strict_types=1);

namespace App\Docblock;

use Temporal\Activity\ActivityOptions;
use Temporal\Workflow;
use Temporal\Workflow\WorkflowInterface;
use Temporal\Workflow\WorkflowMethod;

#[WorkflowInterface]
final class PagesWorkflow
{
    #[WorkflowMethod]
    public function run(Pages $book)
    {
        foreach ($book->pages as $page) {
            yield Workflow::executeActivity('print', [$this->size($page)], ActivityOptions::new()->withStartToCloseTimeout(10));
        }

        return 'printed';
    }

    private function size(array $page): int
    {
        return \count($page);
    }
}
