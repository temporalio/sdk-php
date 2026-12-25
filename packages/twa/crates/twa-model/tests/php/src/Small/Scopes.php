<?php

declare(strict_types=1);

namespace Example\Small;

use Temporal\Workflow;
use Temporal\Workflow\WorkflowInterface;
use Temporal\Workflow\WorkflowMethod;

#[WorkflowInterface]
final class Scopes
{
    private int $round = 0;

    #[WorkflowMethod]
    public function run()
    {
        while ($this->round < 2) {
            $this->round++;
            $scope = Workflow::async(function () {
                yield Workflow::timer($this->round === 1 ? 1 : 9);
            });
            yield Workflow::timer(3);
        }
        $scope->cancel();
        yield Workflow::timer(1);
    }
}
