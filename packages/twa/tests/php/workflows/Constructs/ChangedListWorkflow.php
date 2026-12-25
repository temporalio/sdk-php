<?php

declare(strict_types=1);

namespace App\Constructs;

use Temporal\Activity\ActivityOptions;
use Temporal\Promise;
use Temporal\Workflow;
use Temporal\Workflow\WorkflowInterface;
use Temporal\Workflow\WorkflowMethod;

#[WorkflowInterface]
final class ChangedListWorkflow
{
    private array $routes = [];

    #[WorkflowMethod]
    public function run()
    {
        $options = ActivityOptions::new()->withStartToCloseTimeout(5);
        $routes = yield Workflow::executeActivity('calculate', [], $options, 'array');
        $wait = [];
        foreach ($routes as $route) {
            if (!is_null($route) && !in_array($route, $this->routes)) {
                $wait[] = Workflow::executeActivity('create', [$route], $options);
                $this->routes[] = $route;
            }
        }
        yield Promise::all($wait);

        $wait = [];
        foreach ($routes as $group => $route) {
            $updates[] = Workflow::executeActivity('update', [$group, $route], $options);
        }
        yield Promise::all($wait);
    }
}
