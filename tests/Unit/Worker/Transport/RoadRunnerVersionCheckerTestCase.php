<?php

declare(strict_types=1);

namespace Temporal\Tests\Unit\Worker\Transport;

use Psr\Log\LoggerInterface;
use RoadRunner\VersionChecker\Exception\RoadrunnerNotInstalledException;
use RoadRunner\VersionChecker\Version\InstalledInterface;
use RoadRunner\VersionChecker\Version\RequiredInterface;
use RoadRunner\VersionChecker\VersionChecker;
use Temporal\Tests\Unit\AbstractUnit;
use Temporal\Worker\Transport\RoadRunnerVersionChecker;

#[\Testo\Filter\Group('unit')]
final class RoadRunnerVersionCheckerTestCase extends AbstractUnit
{
    #[\Testo\Test]
    public function testCheckSuccess(): void
    {
        $installed = \JMac\Testing\Double::for(InstalledInterface::class);
        $installed->expects('getInstalledVersion')->times(1)->returns('2023.1.0');

        $required = \JMac\Testing\Double::for(RequiredInterface::class);
        $required->expects('getRequiredVersion')->times(1)->returns('2023.1.0');

        $logger = \JMac\Testing\Double::for(LoggerInterface::class);
        $logger->expects('warning')->never();

        $checker = new RoadRunnerVersionChecker(
            checker: new VersionChecker(installedVersion: $installed, requiredVersion: $required),
            logger: $logger
        );
        $checker->check();
    }

    #[\Testo\Test]
    public function testRoadRunnerIsNotInstalled(): void
    {
        $installed = \JMac\Testing\Double::for(InstalledInterface::class);
        $installed->expects('getInstalledVersion')->times(1)->throws(new RoadrunnerNotInstalledException('Roadrunner is not installed.'));

        $required = \JMac\Testing\Double::for(RequiredInterface::class);
        $required->expects('getRequiredVersion')->times(1)->returns('2023.1.0');

        $logger = \JMac\Testing\Double::for(LoggerInterface::class);
        $logger->expects('warning')->times(1)->with('Roadrunner is not installed.', \JMac\Testing\Matching\Argument::remaining());

        $checker = new RoadRunnerVersionChecker(
            checker: new VersionChecker(installedVersion: $installed, requiredVersion: $required),
            logger: $logger
        );
        $checker->check();
    }

    #[\Testo\Test]
    public function testCheckFail(): void
    {
        $installed = \JMac\Testing\Double::for(InstalledInterface::class);
        $installed->expects('getInstalledVersion')->times(1)->returns('2.12.2');

        $required = \JMac\Testing\Double::for(RequiredInterface::class);
        $required->expects('getRequiredVersion')->times(1)->returns('2023.1.0');

        $logger = \JMac\Testing\Double::for(LoggerInterface::class);
        $logger->expects('warning')->times(1)->with('Installed RoadRunner version `2.12.2` not supported. Requires version `2023.1.0` or higher.', \JMac\Testing\Matching\Argument::remaining());

        $checker = new RoadRunnerVersionChecker(
            checker: new VersionChecker(installedVersion: $installed, requiredVersion: $required),
            logger: $logger
        );
        $checker->check();
    }
}
