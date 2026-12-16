<?php

declare(strict_types=1);

namespace Temporal\Tests\Unit\Router;

use Temporal\Activity;
use Temporal\Activity\ActivityInterface;
use Temporal\Activity\ActivityMethod;

#[ActivityInterface(prefix: 'GetInfoActivity.')]
final class GetInfoActivity
{
    #[ActivityMethod(name: 'ReadId')]
    public function readId(): string
    {
        return Activity::getInfo()->id;
    }

    #[ActivityMethod(name: 'ReadIdTwice')]
    public function readIdTwice(): string
    {
        Activity::getInfo();

        return Activity::getInfo()->id;
    }

    #[ActivityMethod(name: 'Heartbeat')]
    public function heartbeat(): string
    {
        Activity::heartbeat('details');

        return Activity::getInfo()->taskToken;
    }
}
